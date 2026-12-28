# Changelog

## Unreleased

- **The logs on the card are Proto-Zero's.** `proto-zero.log`, `proto-zero.log.1` and
  `proto-zero-session.log` in place of the omega-zero names; the first start after the update
  renames the old ones, and the bug form asks for `proto-zero.log`.
- **The setup page goes in steps.** Games, BIOS files, a Switch's `prod.keys`, RetroAchievements,
  ScreenScraper and Game Hint's AI key each have a step of their own, with a place for each file
  and a Skip. A GBA BIOS or a `prod.keys` sent to its place is kept under the right name whatever
  it was called. A handheld busy for a moment no longer turns a file away for good, and a file
  whose last piece landed as the Wi-Fi dropped no longer stays at Sending.
- **Achievements earned offline are kept until the site has them.** One the site refused was
  taken off the list as if sent. The list also survives power lost as it is written, and a card
  that will not read never has it written over.
- **A download cut off partway is a failed one.** Half an achievement list could take the place of
  the whole one kept for playing offline, and half a label could go on a cart.
- **A damaged `.cso` no longer takes Proto-Zero down** as the shelf looks at it.
- **Saving a cart's look never wipes the others.** With a `Labels/cart_shell.ini` that is not
  UTF-8, as some editors save it, the cart editor refuses to save, and leaves the file be.
- **CONTROLS says what holding POWER does**: it powers off.

## Proto-Zero 3.0.1

- **A new README**, with pictures of 3.0.0: the shelf drawn on made-up games with labels of
  their own, and the settings in several themes, taken on an RG SP. Its download links point at
  the repository's own name, MatanItzhaki12/ProtoZero, as the site's do.
- **Updates ask for the repository by its own name**, MatanItzhaki12/ProtoZero, rather than
  counting on GitHub to send the old one on.
- **An update survives power lost as it ends.** Each file an update brings is on the card before
  it takes the old one's name: on FAT the name could reach the card first, and a battery dying
  right after an update could leave an omega-zero that would not start. Should that happen
  anyway, the launcher finds the program is not one and puts omega-zero.previous back.
- **Fewer copies of the same code.** One CRC-32, one SHA-256 (the sha2 crate's, which Friends
  already brought) and one source of random numbers (getrandom) in place of two or three each;
  the setup page's and Switch Local's random numbers no longer fall back to the clock.

## Proto-Zero 3.0.0

- **Nintendo DS support is gone.** 2.8.0's DS games on melonDS, its DS Game Cards and its
  screen layouts were never released on their own and are left out of 3.0.0. DS games, saves and
  states on the card are left where they are; the update takes melonDS's core off the card, and
  a card that last had a DS game picked starts on the shelf instead.
- **Switch Local asks for prod.keys and takes it from a phone.** Without the file, the link
  screen says Needs prod.keys from your Switch and offers ADD FILE: A opens ADD PROD.KEYS over
  the game, the setup's page with its QR code and address, and a `prod.keys` sent there goes
  to `BIOS/`, checked, the note saying once it is in place. B goes back to the link screen.
- **A wider Switch on the link screen.** The Switch drawn in the adapter's place is wider, a
  Switch's shape, and stays where it hangs: only its radio arcs call out, where the adapter
  drops into the port.
- **American spelling on screen.** The cart editor's Game Boy, SNES and Famicom shells are Gray,
  not Grey.
- **The phone pages take a phone's second connection.** Game Hint's page and the AI key page
  answered one connection at a time, so a phone fetching the page and its screenshot together,
  or asking again a moment after an answer, could be told 503 Busy; they now take four, still
  answered one at a time.
- **Set up from a phone or a computer.** Online, first boot's new HOW TO CONTINUE offers On a
  Phone or Computer: scan the QR code or type the address shown, and the page the handheld serves
  on the Wi-Fi sends games, BIOS files and `prod.keys` straight to the right folders, a piece at
  a time and going on after a dropped Wi-Fi, and signs in to RetroAchievements and ScreenScraper
  and keeps Game Hint's AI key, each sign-in checked before it is kept. On This Handheld signs in
  on the keyboard, now ScreenScraper too, and Skip skips. Settings' new Set Up row offers it all
  again later, and a lid shut mid-setup wakes on the same step.
- **omega-zero-matan is now Proto-Zero.** The About screen, the boot terminal, the link screen's
  WITH, the link adapter's label, the README, the site and the release zip carry the new name;
  the credits to Omega Zero by @oauramos and Slot by Brandon T. Kowalski stay as they were. A
  handheld still named the old default, omega-zero, goes by proto-zero online. Nothing on the
  card moves: the program, its settings and its logs keep Omega Zero's names, and 2.8 handhelds
  still link with and see 3.0 ones as friends.
- **A new logo.** A red helmet lined with circuits behind a slanted black banner, PROTO in blue
  and ZERO in fire, edged in chrome and outlined in white, in place of the title traced from
  Mega Man Zero 2's artwork. It is on the boot screen, alone in the middle of the black in
  place of the BIOS screen's text, and in the README and on the site, which also uses the helmet as its
  tab icon. The logo is Matan's, made with Gemini; its master is `branding/proto-zero-logo.png`,
  and `task logos` makes every size from it.
- **Switch Local.** FireRed, LeafGreen and Emerald on gpSP have a third WITH on the
  link screen, Switch: the handheld opens a room a Switch nearby running FireRed or LeafGreen
  finds in its Union Room or Direct Corner, as it would another Switch, and the game's wireless
  adapter is carried to it. The handheld always hosts, from its second Wi-Fi interface, so home
  Wi-Fi stays connected; the room goes on home Wi-Fi's channel when that is 1, 6 or 11. It needs
  `prod.keys` dumped from your own Switch in `BIOS/`; without it A says so. Ruby and Sapphire
  have no wireless adapter, so no Switch to pick. The other links are unchanged.
  With Switch picked, the link screen shows a Switch in the wireless adapter's place: a screen
  between two grey controllers, hanging and dropping as the adapter does, its radio arcs either
  side.
  Home Wi-Fi on a channel the room cannot share, any 5 GHz one, pauses while the room is open
  and comes back when it closes: left on, it pulled the one radio away and a Switch's join timed
  out. README-FORK's Switch Local section has the steps.
  Once the handheld's game takes a Switch in, the Switch hears what the game said while it
  asked whether to accept, and between new frames the game's last state goes again rather
  than an empty frame, which let the Switch's side drop the link after 4 s. A
  `Config/switch-trace` file logs the room's traffic once a second.
  The room keeps to the game's 60 frames a second: its advertisement now goes out from a
  thread of its own, since each one held the stream up for 70 ms, and with frames backed up a
  frame that only repeats the game's state gives way to one with a command, which carries the
  trade's block fragments.
  A Switch is sent the game's frames only as fast as it sends its own, as a Switch hosting
  does: sent every one, its wireless adapter's queue overflowed and it dropped the link as the
  players walked into the Trade Center. The trace also counts the game's repeated frames and
  shows the latest frame each way.
  A Switch that joined the room now finds the handheld: it waits to learn the handheld's
  address before it says a word, and its own question never reaches it, so the handheld asks
  the Switch's address for the first 12 s, once a second. The game's accept goes out under the
  device id its broadcast named, as the Switch's game expects, so the two games connect.
  A Switch never sends a lost frame again: its frames held behind the gap now go on to the
  game after 300 ms, or at once when 32 are held, instead of waiting for good.
  Trades finish on both sides. After a trade the Switch release runs one save round more than
  a cartridge, which the handheld's game never answered, so the Switch waited at
  "Communication standby" for good: the round is now answered for it, and the later rounds'
  numbers mapped between the two. The game's request for the Switch's party after the trade,
  which reached the Switch mid-round and came back as Bad EGGs, waits until the round is
  answered, and a request the Switch was too busy to take is asked again.
  The handheld can join a Switch's room too, to try. While its game leads no group, the handheld
  looks for a Switch leading a FireRed or LeafGreen group every few seconds, hearing the room's
  adverts through `System/ldnadv.ko`, which now also catches the action frames its Wi-Fi driver
  would drop. Finding one, it joins the room as a Switch would, and its game sees the Switch's
  group under JOIN GROUP; once the game becomes a leader itself, the handheld leaves the Switch's
  room and hosts as before. The new module takes effect after a restart.
  Tried with a real Switch: the handheld finds and joins its room, its game lists the Switch's
  group, both walk into the Trade Center and a trade goes through. After the trade the Switch
  leading runs one save round more than a cartridge and waited for the handheld's game to ask
  it, which it never does, so both stood at "Communication standby": the round is now asked
  for the game, kept out of its sight, and the later rounds' numbers mapped between the two.
  Tried again with a real Switch, whichever side leads: trades finish on both sides and
  single and double battles play to the end, both players walking back out of the
  Colosseum. Multi battles need four players and are untried. One hosted double battle
  stopped once on the handheld with a communication error and the next played through; the
  log showed nothing behind it.
  A Switch now sees the room: it takes only adverts sent to every BSSID, which the handheld's
  kernel lets no access point send, so `System/ldnadv.ko`, a small kernel module of
  Proto-Zero's own (source in `crates/omega-switch/kmod/`, and with the release under
  `System/licenses/`), sends them and loads when WITH › Switch starts.
  A link no longer goes quiet 20 minutes in. A Switch forgets the handheld's address 20
  minutes after it learned it, and its request for it never reaches the handheld, so the
  handheld now sends it its address once a minute for as long as it stays, not only after it
  joins.
  Home Wi-Fi paused for the room now stays off until the room closes: Save Backup's tries to
  rejoin it every 30 s started it again, and its scans took the one radio off the room's
  channel. If Proto-Zero stops without closing the room, the next start of home Wi-Fi brings
  it back.
  Battles work too, as they are: in the Colosseum a Switch and the handheld played two single
  battles in one link, with moves, switching Pokémon and a forfeit from either side, and both
  left the room cleanly, with no change to the link.
- **The card repairs itself.** Once the kernel turns the card read-only, as it does on reading a
  damaged file, nothing can be saved: now the handheld sees it and runs the card check,
  `System/card_repair.sh`, which unmounts the card, checks it with fsck.fat and restarts, saying
  each step on the screen. On the shelf it starts at once; over a game a toast says the card is
  repaired as the game is put away.
- A game's save and resume state are replaced on the card a step at a time, each on the card
  before the next: the old file renamed aside, the new one in, then the old one removed. Replaced in one rename,
  power lost at the wrong moment left Pokemon Emerald's resume state pointing at freed space,
  and reading it turned the card read-only.
- A game whose resume state the emulator refused now writes its own as it is put away: the
  refused state is already kept aside, so nothing is lost by it. Until now that session's
  resume was dropped, and the next start was from the save again.
- **Game Hint.** The in-game menu's new Game Hint asks an AI what to do next from a screenshot
  of the game as it stands, with RetroAchievements on also its rich presence, the status its
  set reads from the game's memory (where you are, badges, party), so the AI knows how far into
  the story you are. It never goes by the account's unlocks, so it works from any save, with
  RetroAchievements or without. **Ask on Phone** shows a QR code that opens
  a page the handheld serves on the Wi-Fi: the screenshot, the question, and ChatGPT, Claude,
  Gemini, Perplexity, Grok and Copilot, each button copying the question as it opens the app, to
  paste with the picture on your own chat plan; the page offers every app, so none is picked on
  the handheld. **Ask AI** sends the question and the screenshot
  from the handheld to Gemini, Claude, ChatGPT, Grok, Mistral, DeepSeek or OpenRouter with your
  own API key, and shows the answer in the menu; **Last Answer** opens the game's last one again,
  kept on the card until Ask AI asks anew. Left and Right on Ask AI pick the service; each
  row stands faint with a note while it cannot ask, off the Wi-Fi or without a key. Settings ›
  Gameplay › Game Hints picks the service, its key (typed, or written in `Config/ai_keys.ini`
  on a computer) and model, and says that Gemini's API has a free tier. On the Wi-Fi, A on API
  Key shows a QR code instead of the keyboard: it opens a page on your phone where the key is
  pasted and saved to the handheld, so a long key need not be typed with the D-pad; a computer
  on the Wi-Fi can open the same page at the address shown under the code. The row reads ADD,
  or CHANGE once a key is saved. Ask on Phone's code has the address under it too.
- Settings › Friends has a Friends List row saying START+MENU opens the list anywhere; A on it
  opens it.
- **Friends.** START and MENU together, on the shelf or over a game, open the friends list:
  friends online first, each with the game they play, and Add Friend, where a friend's code is
  typed. One of you types the other's code and the other accepts; nothing else to sign up for.
  A on a friend offers to join their room, invite them to yours, put their game in, or remove
  them (asked first). Joining and inviting open an online link room with a password made up for
  it, as gpSP's online play does. A small toast in the corner says when a friend comes online or
  starts a game, at most once in five minutes for each friend, so a shaky connection does not
  repeat it. Settings › Friends turns it all on or off, shows your name and code, and chooses
  whether friends see you online and what you play, and whether the toasts show. Friends reach
  each other through public Nostr relays, with no server of omega-zero's own: what you play is
  sealed so only your friends can read it, and the letters between two handhelds are sealed
  between them.
- **First boot sets the handheld up.** Before the clock it asks for Wi-Fi, with Wi-Fi and
  network time on, or CONTINUE OFFLINE. With a network joined it waits up to ten seconds for the
  date, the time and the time zone from the network and skips the clock when they come; then it
  offers to sign in to RetroAchievements or skip, and last asks for the handheld's name: the
  RetroAchievements user's, or omega-zero, kept or changed. The name is the one online rooms and
  friends see.
- **GBA games run on gpSP by default**, the quicker core on the handheld and the one with
  online link play (and so friends' invites). mGBA is a press away in the core picker, or the
  default again in Settings › Gameplay › Emulators. A GBA game resumes from the state of the
  core it runs on, so a game moved from mGBA starts from its save rather than its last state;
  mGBA's states stay on the card for when it goes back.
- START on the shelf opens the core picker as it is let go, and not at all when another button
  was pressed while it was held, so a chord with START no longer opens it too.
- **Borders**: a little pastel console round a picture that leaves the screen bare, its system's
  touches in the room either side (a Game Boy's D-pad and buttons, the SNES's four colours), a
  sparkle and a heart in the corners, for the Game Boys, the SNES, the PlayStation and the PSP.
  On by default, in Settings › Display › Borders and each game's menu; a border of the player's
  own in `Overlays/` is drawn instead.
- **Nintendo DS support is removed in 3.0.0.** DS games no longer stand on the shelf, and
  Settings and the in-game menu lose the DS's rows. Nothing of yours on the card is deleted: DS
  games, saves and states stay in their folders (`Games/NDS`, `Saves/NDS`, `States/NDS`), just
  not shown. A DS game left in, picked or among the favorites and recents from 2.8 is passed
  over. The online update removes the melonDS core and its source from `System/` where an
  online update put them there; a card copied from the 2.8 zip keeps
  `System/melonds_libretro.so` until it is deleted by hand.
- **Settings say things one way.** Every note fits its line whole; a setting has one name and
  one note in Settings and the in-game menu (Achievements, Wi-Fi, Shelf Order, Saves Order);
  restoring from the NAS, forgetting a network or a device, signing out of RetroAchievements and
  taking a game off Recents each ask YES or NO first; the bar names what X and Y do on Saves,
  Game Hints, Update and Account, and START HEADPHONES on Bluetooth; a row a press is refused on
  is dim and says what comes first; CONTROLS lists L2 and R2 on the shelf, X on Recents and a
  PSP game's own stick setting; numbers stop at their ends, dates read Nov 12, 2026.

## omega-zero 2.8.0

Never released on its own: what follows ships in Proto-Zero 3.0.0, except Nintendo DS games,
taken out again before it.

- **Nintendo DS games**, on libretro's melonDS (recompiled, its 3D on a thread of its own), from
  `Games/NDS`. Each stands on the shelf as a **DS Game Card**, drawn after a real one: dark grey,
  its label in a well cut back at the lower left corner, the slot's arrow moulded under it.
  Pokémon Black and White come in clear black and clear white, Black 2 and White 2 in solid.
  Labels come from ScreenScraper (system 15) as the other carts' do.
- **The two screens on the handheld's one**, as Settings › Gameplay › Nintendo DS › Screens and
  each game's menu (Display › DS Screens) have it:
  - **One Screen**, after [Pokémon Fulldex](https://github.com/mamesj/pokemon-fulldex): the game's
    screens told apart by the functions that drew them, and each laid out as one view. In
    **Pokémon Platinum** the overworld and its menus fill the screen, the Pokétch left out; in
    a battle the commands and the moves are cut from the touch screen and laid in a band under
    the battle, the D-pad moving an outline over them and A or B touching them; Professor
    Rowan's two touch-only questions stand at the side, A and B answering them; the keyboard
    stands under its question; the Underground keeps its radar in a corner. A game with no
    layouts of its own shows as Focus.
  - **Focus**: the top screen, but while only the touch screen has anything on it.
  - **Picture in Picture**, **Stacked** and **Side by Side**.
- **SELECT+Y swaps the screens**, and **holding L2** makes the D-pad a cursor on the touch screen
  and A a touch (or a press of L2 turns it on and off: Touch Cursor, for each game or in
  Settings).
- melonDS keeps a DS game's save in `Saves/NDS`, under the game's name, which Save Backup, Sync
  From Backup and the automatic backups take as any other save. A DS game rewinds nothing, and is
  autosaved as a PSP game is. RetroAchievements checks DS games too (console 18).
- melonDS reads a game from its file as the game asks for it rather than all at once, so
  Pokémon White 2's 512 MB fits beside omega-zero, and a frame omega-zero will not show (one run
  to catch up) is not drawn. A DS game that misses a refresh catches it up, a picture dropped
  rather than the game slowed.
- **A Trainer look for the shelf**, in Settings › Shelf › Theme, as the rest of omega-zero in
  pixels and dark, with nods to the monster-catching games:
  - Two backgrounds: **Capture**, rows of small red-and-white capture balls, every other row half
    a ball over, and **Tall Grass**, tufts of a route's grass.
  - Six colors: **Trainer**, a dark grey with menus in a capture ball's red, and one for each of
    the Game Boy Advance's games, **Ruby**, **Sapphire**, **Emerald**, **Fire Red** and **Leaf
    Green**, a dark grey leaning toward the game's color with menus in it.
  - **Custom**, past the last named color: the Theme's new **Hue** row turns it round the hue
    circle 10° at a time, and every screen's menus take it. `backdrop_colour` keeps it as
    `custom-<hue>`.
  - Over Capture or Tall Grass a favorite wears a little capture ball rather than the star.
- **Update is smarter about channels.** Before offering a release, it asks GitHub how the
  release's commit stands to the running build's:
  - A release of the very same build, as a test build is once `main` takes it with only its
    version number moved, is not downloaded again: the console takes its name (kept in
    `System/.version`), and Update and About say it.
  - A release the running build already holds all of, as the releases' latest is to a newer test
    build, is not offered, so switching from test builds to releases and back no longer asks to
    reinstall.
  - Where GitHub cannot be asked, Update offers as it did.

## omega-zero 2.7.3

- A UMD's sheen leaves its hub bare: the white middle with "UMD" on it is moulded plastic, not
  the disc's foil print, so only the printed ring round it shines.
- **No more "The internal battery has run dry"** in Pokémon Ruby, Sapphire and Emerald, and the
  other games with a clock, on gpSP. gpSP took the bits a game writes to the cartridge's clock in
  the wrong order, so Emerald's "24-hour clock" status (0x40) was kept as 0x02, and every state
  kept it so; the game only looks at the clock as it boots, so the next clean boot after a
  session found the clock "run dry". A patch to gpSP (`cores/gpsp/rtc-lsb-first.patch`) takes
  them in the chip's order, clears the status on the chip's RESET, starts each game loaded with
  the clock as a cartridge's is, and puts right the status in states made before it.
- An automatic backup is never made of a blank save (all erased, or all zero), as a core writes
  for a game whose save was deleted: kept, it would push out one that holds a game.
- The cart editor shrinks the cart a little beside its panel, the two level in the middle of the
  screen; **Undo** puts back the look the cart had as the editor opened, and **Default**
  (Original before) the cart's own.
- American spelling on every screen: Color, Color Correction, the Theme's Color.
- **The cart editor**: SELECT+START on the shelf slides the row to the left and a panel in on the
  right, for the cart picked: its Color (its system's classic shells first, then plain colors),
  Hue and Shade, its Finish (solid, clear, glitter), a Game Boy pak's or an SNES cart's Shape,
  and a PlayStation disc's own color. Every change shows on the cart as it is made, on the label
  workers; Save keeps it in `Labels/cart_shell.ini` as Slot's Cart Studio would, Original puts
  back the cart's own look, and B undoes. In a game SELECT+START stays the game's.
- **The shelf follows the card live**: a game copied onto the card or taken off it, a label added
  or drawn over, and a cart's colors set in `Config/cart_shell.ini` or the labels' own configs
  all show on the shelf within a couple of seconds, over SSH or otherwise, with no restart. A
  thread of its own at low priority looks at the card every two seconds, cheaply (when each
  system's Games and Labels folders and every label were last changed), scans it only when
  something moved, and draws new games' faces itself; the shelf then uploads them, stands its
  rows again with the cart picked kept picked, and has changed labels cut again on the label
  workers. With a game in, it waits until the shelf or a menu is up again.
- **The holo sheen on every UMD**: a PSP game picked on the shelf has the sheen over its label
  as a clear GBA cart does, whatever its shell, since a UMD's label is under its clear window.
  Holo Sheen off, none has it.
- **Backups to the NAS**: Save Backup copies the backups Saves keeps beside the saves, under
  `Backups/<system>/<game>/<date and time>/` in the folder picked, a folder for every game, each
  backup's name with it. Only what changed goes, in the same passes as the saves and after them;
  a backup the handheld deletes stays on the NAS; and Sync From Backup never offers one as a save.
- **Backups can be named**: A on a backup in a game's SAVE panel brings up the keyboard, its name
  already typed; the row then shows the name, and its note the date and time it was made. A
  blank name goes back to the date. A named automatic backup is kept by hand from then on, so the
  newest automatic ones never replace it. The name is kept in a `.name` file inside the backup's
  folder, which keeps its date and time, and is no part of the save it puts back.
- **Achievements checked on a core of their own**: a game whose memory is small enough to copy
  every frame (a GBA's 352 KB, a SNES's, a Game Boy's) has it copied as each frame ends, and a
  thread of its own checks every achievement against the copy, frame by frame in order, while
  the core runs the next. Nothing is skipped, so hit counts and changes from frame to frame hold
  as before; an achievement pops a frame or two later. Resets (a state loaded, a rewind) go
  through the same queue, in their turn. A PlayStation's 2 MB and a PSP's 32 MB are still
  checked as they run. Fast-forward with achievements on runs as fast as without them, near
  enough: in FireRed they took 0.63 ms of each frame on the emulator's own core.
- Each hold of fast-forward logs what a frame cost, RetroAchievements' share of it, and what a
  present took after its frames ran.
- **Pokémon FireRed Rev 1 runs at full speed on gpSP**: gpSP finds a game's idle loop by its
  code alone, and FireRed's entry is Rev 0's, whose WaitForVBlank stands 20 bytes before Rev 1's;
  so Rev 1's loop was run turn by turn, and fast-forward topped out near 2.5x where Emerald
  reached 6x. A patch to gpSP (`cores/gpsp/firered-rev1-idle-loop.patch`) takes Rev 1's loop,
  where its bytes are that loop.
- Settings is as tall as its rows and no taller, in the middle between the bars, rather than
  filling the page round ten rows.
- X on Update stops a download where it is: curl is ended at once rather than at the file's end,
  so an update of one file, the program alone (a test build to its release), stops too; a stop
  asked as the last file comes in is taken before anything is put in place, and one asked once
  the files are going in is refused rather than said and not done.
- Fast-forward keeps a new picture every refresh on a core that fits at least three of its
  frames in one (gpSP), playing a little short of its speed where a game grows heavy, as in
  Pokémon's Viridian Forest, rather than showing every other picture; only a core slower than
  that (mGBA in a heavy scene) still plans a present across two refreshes. Each hold of
  fast-forward logs how fast it played, and how often it took two refreshes.
- **Settings, GENERAL first**: Date & Time, Network, Bluetooth, Update and About stand on top,
  and CONFIGS under them: Display, Gameplay, Shelf, RetroAchievements and Saves. Settings opens
  on Date & Time.
- **Theme and Labels moved into Shelf**, at the foot of SHELF; B from either comes back to
  SHELF, on its row.
- **Sort Games by play time**: on SHELF, each system's shelf and FAVORITES stand the most
  played games first (the rest by name), the cart picked staying picked, and a game played moves
  up as its cart comes out. SAVES has its own Sort Games for the games listed under each system.
- SAVES opens as quickly the first time after a boot as after: the card's free space, which a
  FAT card counts through its whole table the first time it is asked (near a second on the
  handheld), is measured on a thread from boot, and the save folders read once then too.
- About shows a test build's version as Update does, V2.7.3-T12, not only the release's.
- **Settings, set out as the games' menu is**: CONFIGS opens with **Display ›**, which holds how
  games are drawn: Screen Filter, Game Boy Palette, Color Correction, Frame Blending, and now
  **Brightness** and **Blue Light Filter** as well, which were only in a game's menu or on
  SELECT before. GAMEPLAY keeps how games play, in the games' menu's order: Fast Forward, Fast
  Forward Sound, Rewind, Turbo Buttons, Run-Ahead, Rumble, Load State on Insert, Save State on
  Eject, then Online Play and Emulators. The games' menu calls its page DISPLAY, and its
  rows have the same names, notes and values as Settings'.
- **Auto Backup keeps a set number**: OFF, KEEP 1, 3, 5 (as it starts) or 10 automatic backups
  for each game, the oldest deleted as each new one is made, so they never pile up on the card.
- **An update can be stopped**: X on Update puts off an update offered, until the next look for
  one, and stops one downloading before its next file, leaving the card as it was. The row's
  note says so.
- Tests: the headless OpenGL surface is one at a time in a test run. Mesa drawing on many at once
  corrupted its heap on a 28-thread host.
- Settings › Saves is easier to find your way round:
  - SAVES lists **NAS Backup**, **Search Games** and each system with games that have anything
    saved, with how many. A system opens its games, each with how big its save is.
  - **Search Games** finds a game by part of its name, typed on the keyboard, in any case.
  - A game has its **Save** and its **Save States**, each a panel of its own. SAVE holds the
    Current Save and Back Up Now, then, under a Backups heading the cursor passes over, each
    backup named for the date and time it was made; STATES the resume point and saved states.
  - On the current save, a backup or a state, **X deletes it** and **Y restores it**: a backup is
    put back as the save, a state made the one the game resumes from. Each asks first, in a panel
    over the rows with B NO and A YES, its note saying what yes means.
  - SAVES opens at once on a full card: the card is read a folder at a time for every game in
    it, rather than every folder once a game, which held the panel's slide in for a moment.
- **Play time**: how long each game has been played, and when last, counted while it is on
  screen (not under its menu), shown in Saves: "Played 3 h 5 min, last 2 days ago".
- **Auto Backup** (Saves, on to start): a game's save is backed up by itself as the game goes in,
  on a thread of its own, and only where it changed since the newest backup. Only the newest few
  automatic backups are kept, each named with "(Auto)"; the ones kept by hand all stay.
- **Back Up All Saves** in Saves keeps a copy of every game's save at once.
- **X on Save States** deletes every one of a game's states, asked first: a PSP state is 40 MB.
- **Card Space** at the foot of SAVES: how much room is left on the card, of how much.
- A long list says so: small arrows at the end of the note's line show there are rows above or
  below the panel.
- The screen dims behind a question (Remove from favorites?, and Saves' questions), so the
  question stands out from what it is about.
- A search in Saves lists each game with its system, as it lists every system's games.
- Update says TEST before the version while a release runs on test builds, so the channel is
  never taken for the releases.
- The headphone jack, read 20 times a second, is looked for in the bytes the kernel gives, only
  its own line made text.
- Code: 28 more Clippy lints are enforced across the workspace, for work done for nothing
  (clones, defaults built and not taken, strings grown a format at a time, collections made only
  to be walked), for what can panic or overflow at the edges (Instant arithmetic, midpoints), and
  for the house style; every one of their hits in 98 files fixed.
- Repository: LF line endings in every checkout, a Windows one included (`.gitattributes`);
  Dependabot for the crates and the Actions, weekly; a RustSec audit of `Cargo.lock` on every
  change to it and weekly; `SECURITY.md`; status badges on the README.
- rustix 1.1.6, past RustSec's RUSTSEC-2026-0486. ttf-parser, which reads the bundled fonts, is
  unmaintained with no version after it: the audit knows it, in `.cargo/audit.toml`, and why.

## omega-zero 2.7.2

- **Saves** in Settings, in place of Save Backup: every game with a save, a backup or a state on
  the handheld, by system and name, and NAS Backup, which opens what was Save Backup. A game's
  panel shows its save, with its size and when it was saved; **Back Up Save** keeps a copy on the
  handheld, under `Backups/`; each backup kept is put back with A, or deleted with Y; each save
  state, the resume state written as the game stops among them, is deleted with Y; and **Delete
  Save** starts the game anew. Each asks first, its note saying so, and acts on the same button
  again. Putting a backup back or deleting the save keeps the save as it was as a backup of its
  own, and sets the game's resume state aside, as it holds the save the game had.
- **Test builds**: a push to the `test` branch puts out a prerelease named for the version and
  the run, `v2.7.3-test.12`. Left or Right on Settings' Update switches between releases and test
  builds; the channel switched to is looked at quietly, and its newest shows as INSTALL as any
  update found does. Switched back, the latest release is offered, so a test build is left for it.
- Update names the version it installs: INSTALL V2.7.3, and a test build's run, INSTALL V2.7.3-T12.
- Taking a game's star off asks first: Y on a starred game puts up a FAVORITES panel, "Remove
  from favorites?" in a panel as small as the question, with B NO and A YES on the bar.
  Starring a game asks nothing.
- A PSP game no longer stutters once a minute. Its autosaved state is 40 MB, and written whole
  it held the game's reads of its disc for some seconds: it is now written in slices, the
  game's reads going between them, and every five minutes rather than every minute. A state is
  still written as the cart comes out and as the console sleeps.
- Wired headphones pulled out go silent within a twentieth of a second, rather than playing a
  moment of the game from the speaker: the jack is read every 50 ms, and the first empty read
  silences the sound while the unplug is made sure of.
- Wired headphones well in no longer move the volume to the speaker's, mute the speaker or cut
  the sound for a second, as at boot. The jack's pin reads empty for most of a second at times
  with the headphones in: they are now believed out only after 0.6 s of empty reads, a read of
  the jack that fails changes nothing, and the sound plays on while a read is in doubt. The
  jack's list of pins holds at times another driver's label that is not text, which made the
  whole read fail: it is now read past it.
- AirPods hearing their wearer talk turn down only the sound going to them, never the speaker
  or wired headphones while the AirPods are only in reach.
- The log says each time the sound moves between the speaker and headphones, and each read of
  the jack that disagrees with what is believed of it.

## omega-zero 2.7.1

- Bluetooth headphones' volume no longer jumps back and forth as the volume buttons are pressed.
  Headphones take a volume a moment late and say the one they had until then, which was taken
  for a change made on them. A press now reaches them at once rather than up to a second later.
- The volume gauge shows the headphones for Bluetooth headphones as it does for wired ones.
- Sound leaving headphones, wired or Bluetooth, is silent at once: no burst of the game from
  the speaker as they disconnect or come out of the jack. Wired headphones pulled out mute the
  speaker, as Bluetooth ones disconnecting already did.
- The headphone jack is believed plugged or unplugged once it reads the same twice running, so
  one odd read never moves the volume between the headphones' and the speaker's.
- Menu Sounds and Menu Music start at 5 of 10, as loud as 10 was, with as much again above it.
- Where the sound goes, the speaker, wired or Bluetooth headphones, is decided in one place
  (`app/sound.rs`), with the volumes, mutes and moves between them.

## omega-zero 2.7.0

- The menus have sounds: a soft tick as a cursor moves, a chime up as a menu opens and down as
  it closes, and a glide as the shelf changes. Settings › Shelf › Sound turns them off or sets
  their volume.
  A press that changes nothing makes no sound, and a game's buttons make none until a menu is
  opened over it.

- A gentle tune plays on the shelf and in its menus, a slow pad, bass and music box made as it
  plays. It fades out as a cart goes in and back in on the shelf. Settings › Shelf › Sound
  turns it off or sets its volume.

- SELECT + X in a game takes a screenshot, a PNG at the game's own size in
  `Screenshots/<system>/`, named after the game and the time.

- X on the Recents shelf takes the game picked off it, as on Slot. It stays on its own shelf.

- L2 on the shelf goes back to its first cart, and R2 picks one at random.

- Games with a clock on the cart, such as Pokémon Ruby, Sapphire and Emerald and Boktai, read the
  time in your time zone, as Date & Time has it, rather than UTC, so berries, tides and the sun
  follow your day.

- A PSP game's disc spins smoothly as its game loads. The spin had a stutter that was never
  the frame rate: the UMD's disc was drawn spinning only while the cart stood square to the
  screen, and a cart still swaying at the top of its rise flicked between its spinning disc and
  its still label. The cart now squares up as it rises. The disc spins up the way a drive spins
  one up, slowly off the mark and then fast, to a real disc's speed in about a second and a
  half, and as it gets too fast to be seen turning it fades into a blur of rings, as a spinning
  disc looks to the eye, rather than strobing from place to place. The UMD stays up at the top
  of its rise until it has spun at full speed a moment, then goes in, and the game's core opens
  only once the screen has gone dark, so the core's opening never stalls the animation. The game
  starts about two seconds later than before.

- Settings › Shelf › Sound opens SOUND: Menu Sounds and Menu Music on or off, and each one's
  volume, from 1 to 10.

- Sounds no longer cut each other off. One that starts while another is playing is laid over it,
  and a sound over a game's or the tune's sound no longer pushes it later.

- Every line of `omega-zero.log` starts with the seconds since omega-zero started, so the gaps
  in a slow start or a stall can be read off it.

- The README is rewritten for this fork: what it is, where it comes from (Omega Zero and Slot,
  now at slot-cfw/slot), and what it can do. `DEVELOPING.md` maps the code and shows how to
  add a setting, a screen, a toast or a sound.

- For developers: `scripts/sim.sh` runs the frontend off screen, a script of presses in and PNG
  frames out, on the computer or, through the `sim` workflow, on an Arm runner held near the
  H700's speed. A test draws a UMD going in frame by frame and fails on a jerk or a strobe.

- For developers: settings are kept by one table in `omega-store`, so a new one is a field, its
  default and one line, and a test pins the file so older versions still read it. Link play
  and saves have their own files under `app/`. Every crate has its summary and shares one set
  of lints, and `.editorconfig` keeps editors to the project's style.

## omega-zero 2.6.8

- A UMD's hub is a real one's: white, UMD across it in blue and UNIVERSAL MEDIA DISC under it
  in small grey letters. It is an element of its own, laid over the disc's print rather than
  part of its label art, and it stands still over the disc as the disc spins while the game
  loads. A white ring a render of a UMD leaves round its hole is taken into it.

- Restarting takes START and a held POWER, as powering off takes a held POWER: START with POWER
  held, in either order, restarts once POWER has been held as long as a power-off takes, and
  both let go of sooner do nothing.

- A game no longer stalls as it starts while RetroAchievements loads it: a PSP game's disc
  stopped for a third of a second, and a GBA game for a second. The game is hashed on a thread
  of its own, and only its hash handed to the achievements client; the site's answers, which
  take the client up to a second to take in, are taken in on another; and the screen and the
  game look in on the client only when it is free. Hardcore's check still waits for it.

- Putting a PSP game away no longer holds the shelf up as it comes back: its core closes on
  the emulator's thread, and the next game's core waits for it rather than the screen.

- The autosave no longer hitches a game once a minute: the core's state is taken and written on
  the autosave's own thread, rather than the screen waiting for the core to give it up.

- A cart coming out has its state taken and written to the card on a thread of its own, so
  its slide out waits neither for the core to give the state up, a tenth of a second for a
  PSP game, nor for the card. The same game put back in at once waits for the write before it
  reads its resume, so it picks up where it was; another game starts without waiting for it.

- Starting a game no longer stalls as the one put away before it is still being written to the
  card. The small files omega-zero keeps there, its state, Recents, Favorites and the note of
  a game starting, are written on a thread of the card's own, in order, the newest of each
  file only; each waits on the card behind the game's state, which the screen waited out with
  it. Powering off and restarting wait for them.

- Save Backup looks for a save once it is written, rather than as the write begins, so an
  autosave's or an eject's save is copied on that pass rather than the next.

- A game is known to RetroAchievements sooner: requests go to the address the site was last
  reached at rather than looking its name up each time, a lookup the handheld's Wi-Fi now and
  then leaves unanswered for five seconds, after which the game was loaded from what was kept
  on the card. An address that stops answering is looked up afresh.

- Animations step by the time between the frames the panel shows, rather than by when each
  frame began, which moved with how long recent frames took to make: a PSP game's spinning
  disc jolted a few degrees each time it moved, though every frame reached the panel on time.

- gpSP is libretro's own, built from its source with no patch: what the two patches did,
  omega-zero does from its side, so a newer gpSP can be taken as it is. Its code cache has room
  kept for it beside gpSP's code from the moment omega-zero starts, and, as gpSP makes it, the
  only room near its code: it never starts with no cache, nor with one at the edge of its
  reach, which crashed a game as it started. Its link buffers are cleared as a session starts
  and ends, as the patch for Advance Wars' session flip did. README-FORK.md says how.

- A slow frame says in `omega-zero.log` where its time went, step by step, and a request to
  RetroAchievements that failed says why. README-FORK.md has what each thread does and what the
  log says.

## omega-zero 2.6.7

- A PSP game's disc spins in its UMD's window as the game loads: the disc is drawn on its own,
  turned by the GPU, and a game not ready by the top of the UMD's rise holds it there, spinning,
  until it is, then it goes in. A game ready sooner goes in as before.

## omega-zero 2.6.6

- AirPods are changed by nothing the handheld does but what is asked of it in the
  HEADPHONES menu: the packet that turns on what they keep for Apple's own devices is sent
  only once Adaptive is picked, rather than each time they connect, and connecting reads them
  only, as a phone they also belong to may count on how they were.
- Headphones connected without their sound are asked to connect it twice at most, then left
  be, rather than every 15 s, so a phone taking them back is not fought for them.

## omega-zero 2.6.5

- The game's menu lists Wi-Fi's networks and Bluetooth's devices: Y on Wi-Fi or Bluetooth in
  its SETTINGS page, and A joins a network (saved or open; a new one with a password is joined
  from Settings, which has the keyboard) or pairs, connects or disconnects a device. X looks
  again.

## omega-zero 2.6.4

- START held, then POWER, restarts the handheld, as POWER held, then START, did already.
- A game's sound is 26 ms closer to it: the ring under it is kept 2.4 video frames full rather
  than 4, as menu sounds, mixed in at its front, already were.
- A game's core is opened, and its resume state read off the card, on a thread of their own,
  so the cart goes on going in smoothly meanwhile; a PSP game's took long enough to stall it.
- Headphones connecting say so in one toast with the mode they connected in, rather than the
  mode first and the connection after.
- A UMD's scanned label has UMD across its hub, as a generated one has, and a darker ring
  where the hub meets the print.

- omega-zero checks for an update by itself, once a boot, as Wi-Fi joins a network (at boot or
  later): one found is told of in a toast, and Settings > Update offers to INSTALL it.
- An update found stays on Settings > Update until it is installed, closing Settings or not.
  UP TO DATE, and what went wrong, go after 4 seconds, or as Settings closes.

## omega-zero 2.6.3

- Headphones switched to another noise control mode on themselves, by a stem or a touch, say
  the mode in a toast.
- A noise control mode picked in the menu is sent once the row has rested on it for half a
  second: stepping from noise cancelling past Adaptive to transparency goes straight to
  transparency.
- Headphones that connect are set to their volume here before the sound goes to them, so they
  never play for a moment at whatever they were left at. Toasts say when the headphones connect
  and disconnect, and the speaker is muted as they disconnect.
- The headphones' menu has the case's battery on a row of its own, beside the buds', and the
  AirPods' beacon fills it in where their channel has not said it.
- The game's menu has Wi-Fi and Bluetooth on its SETTINGS page, to switch each on or off.

## omega-zero 2.6.2

- Headphones that connect by themselves get the game's sound: AirPods taken out of their case
  reconnect without their A2DP stream, so the sound stayed on the speaker. Headphones connected
  for 3 s without it are asked to connect again, which brings it.
- Bluetooth headphones' own volume is the volume while sound goes to them: the console's
  buttons set it, and a swipe on AirPods (or the volume on any headphones) shows on the gauge
  and is kept. The sound is no longer turned down twice.
- Noise control set quickly, a step after a step, stays where it was set: the modes the
  headphones say back on their way to it no longer pull it back. A mode changed on the
  headphones themselves shows in the menu, as AirPods are asked for their notifications until
  they answer.
- The game menu's Headphones row shows only once the headphones have said something, and their
  page goes back to MENU, and Settings' back to Bluetooth, if they go while it is open.
- On headphones connected, Bluetooth's bar says Y FORGET and START MENU, which fit, rather than
  three hints that ran off its end; X still looks for devices.

## omega-zero 2.6.1

- Bluetooth headphones play the game's sound. They connected and dropped at once, as nothing
  on the handheld took audio over Bluetooth: Bluetooth now starts bluez-alsa beside bluetoothd,
  the sound moves to the headphones while they are connected and back to the speaker when they
  go, and they keep a volume of their own, as wired ones do. The sound is written to them as
  little ahead as bluez-alsa takes, for as little delay as the headphones allow.
- AirPods and Galaxy Buds have a HEADPHONES menu: START on them in Settings > Bluetooth, and
  Headphones in the game's menu while they are connected. Noise control (noise cancelling,
  Adaptive, transparency or ambient sound, and off, as each pair has them), AirPods'
  conversational awareness, which turns the game down while you talk, and how much of the room
  their Adaptive lets in, and the battery of each bud and the case.
- AirPods are talked to over Apple's own protocol, as LibrePods worked it out, and read their
  battery from the beacon AirPods send, as OpenPods does, where that says none. Galaxy Buds
  (Buds+ and every pair since) are talked to as GalaxyBudsClient does.
- A toast says when the buds run low: at 20%, 10% and 5%, each once until they charge.
- Settings > Update brings the card's whole System folder to the new release and fetches only
  the files that changed, as small patches where it can: a release publishes a manifest of
  every file and its SHA-256, and patches from the three releases before. The cores, the
  scripts and PPSSPP's files now update too, not only omega-zero. The cores' source archives
  stay in the release's zip. Updating from 2.6.0 still brings omega-zero alone; Update once
  more on 2.6.1 brings the rest.

## omega-zero 2.6.0: PSP

- PSP games, on PPSSPP 1.20.4: put them in `Games/PSP` as `.iso`, `.cso`, `.chd` or `.pbp`. A PSP
  game stands on its own shelf as a UMD, after photos of real ones: a shell whose top is a half
  circle and whose foot is square, a round clear window across its front showing the disc's
  printed side (its label, from ScreenScraper's PSP system), the PSP logo and a pad moulded on the
  foot. It comes in smoky clear plastic, which `cart_shell.txt` can change, and its label's holo
  sheen runs in rings, the way a CD throws the light.
- A core can draw on the GPU: PPSSPP draws with OpenGL ES on a context of its own, sharing its
  frames with omega-zero's, which shows them as any core's.
- A PSP game fills the screen's width by default (Fit), keeping its shape; Settings > Gameplay >
  PSP Screen sets it to Fit, Actual (480x272) or Stretch, and a game's menu (SCREEN > Picture)
  sets it for that game.
- The PSP's stick is the D-pad while L2 is held, by default; a game's menu (GAMEPLAY > D-Pad as
  Stick) makes it the D-pad until L2 is pressed again, or never, for that game.
- RetroAchievements for PSP games, known by their disc's PARAM.SFO and EBOOT.BIN; a `.cso` is
  read for its hash as an `.iso` is.
- Save Backup copies PSP saves with the rest, and Sync From Backup offers a PSP save's folder as
  one save, named for its game, and copies all of it back together.
- A label is opaque over a clear shell: what is behind the plastic no longer shows through it.
- A PSP game's label is looked up on ScreenScraper by the game's ID (ULUS-10466 and the like),
  read from the disc without reading all of it; a disc label is trimmed to its print and centred,
  and its clear middle shows the metal hub a real UMD has.
- A PSP game has no fast forward (PPSSPP keeps its own pace), and its L2 reaches the game's stick
  setting rather than being taken for rewind: held L2 makes the D-pad the stick again.
- Saving, backups and label cutting run at a lower priority than the game, so a game stutters less
  while they work.
- The fork is omega-zero-matan: its name, its updates (from MatanItzhaki12/omega-zero-matan), its
  boot screens and About page say so, crediting Omega Zero by @oauramos.

## omega-zero 2.5.3

- The cart picked on the shelf turns as it comes to the middle, to where its sway reaches on
  the side it came in from (from the right, its right side to the back; from the left, its
  left), eased over a third of a second, and its sway goes on from there rather than starting
  again from the middle. It no longer leans the other way into the scroll first.
- Save Backup looks for a network before it tries the NAS. With none, saves wait and nothing
  fails: Back Up Now says NO WI-FI, no failure toast shows, and it looks again every 5 seconds,
  copying as soon as the handheld has an address. While it waits, Wi-Fi, when it is switched on,
  is asked to join a saved network again, every half minute at most; switched off, it stays off.
- A connection to the NAS that fails is tried once more 2 seconds later, as a radio that dozed
  can drop the first.
- The link session tests wait for their host to listen rather than a fixed 150 ms, which a busy
  machine could miss.

## omega-zero 2.5.2

- A save made in a game is backed up: the backup waited for nothing as it was asked, so it looked
  at the Saves folder before the game's save was written there, called everything copied, and
  looked again only minutes later. It now waits 3 seconds for the save being written, even when
  the ask comes with a change of NAS or folder.
- Save Backup's toasts have a SAVE BACKUP title of their own, and the log says how many saves
  each backup copied.

## omega-zero 2.5.1

- Settings > Save Backup has Sync From Backup, under Back Up Now: FROM BACKUP lists the saves on
  the NAS unlike the handheld's, or not on it, by game. A on one asks, A again copies it onto
  the handheld. The handheld's own is kept first in `Config/save_backup_undo/`, and the game's
  resume state set aside, as it holds the save the game had: the game starts from the one copied.
- A backup that fails is tried again after 5 seconds, then 10, 20 and 40, then every minute,
  rather than after a minute at once; and at once when Save Backup is opened or Wi-Fi comes back.
- A toast at the top of the screen says when saves were backed up, and when a backup failed: a
  failure once, not again until saves copy again.
- The log says what the NAS answered in full when it could not be used.

## omega-zero 2.5.0: Save Backup

- Settings > Save Backup copies every save on the card to a folder on a NAS over Samba (SMB 2
  and 3), as each is made. FIND NAS lists the NASes answering on the Wi-Fi by name, with a row
  to type one's address; User and Password are typed on the keyboard, none signing in as a
  guest; FOLDER lists the NAS's shares and their folders, opens them, makes a new one, and picks
  the one open. Back Up Now says where it stands and copies at once.
- What is copied is the card's whole Saves folder, whatever wrote it, so a system or emulator
  added later is backed up with no change. Only what changed is copied, as `Config/save_backup.list`
  keeps it, each over the one on the NAS by way of a file beside it renamed over it. With no
  network, or the NAS away, saves wait, and the newest of each is copied once the NAS answers:
  after the next save, when Wi-Fi comes back, or within minutes. The first time, or after
  another NAS or folder is picked, the whole Saves folder is copied.
- The shelf comes up on the game it was on when the handheld went off, on the same shelf, the
  game not opened: a game that was playing is still picked up again as before.
- The holo sheen is the clear and glitter carts': a cart in solid plastic has none.
- The Settings window holds a seventh CONFIGS row, Save Backup; on a 480-line screen it reaches
  up over the top bar to hold every row.
- Tests: Save Backup against a real Samba server when one is named (from the panel down to the
  file on the server), LAN play end to end (a room opened, found as RetroArch looks for rooms,
  joined with its password and a wrong one turned away), the shelf's cart at power-on and the
  sheen's shells.
- The README and README-FORK describe everything since 2.1.2: link play nearby, on the LAN and
  online, Run-Ahead, the holo sheen, START + POWER restarting, Save Backup and the files and keys
  they keep.

## omega-zero 2.4.3

- LAN play with RetroArch: Local has WITH, omega-zero or RetroArch. With RetroArch, a GBA game
  on gpSP links over the cable with RetroArch on the same Wi-Fi through its netplay, straight,
  with no relay or lobby: HOST opens a room RetroArch finds in its own room list, and JOIN lists
  the rooms on the Wi-Fi, as RetroArch looks for them. RetroArch answers only while it hosts
  with its relay off.
- Joining online no longer shows PASSWORD and SERVER, which are the host's: a room with a
  password says so when lit, and A asks for it, naming whose room it is, as RetroArch does. A
  wrong one asks again.
- Online, JOIN has ADVANCED, and under it ADDRESS: an address to join at past the lobby, such
  as a friend's RetroArch hosting with its port open, or over a VPN.
- The LINK panel says when a link goes through RetroArch's netplay. The rooms playing your
  game come first in the list, then those with no password.

## omega-zero 2.4.2

- The LINK panel's values end in one line: NAME's and PASSWORD's, which have no arrows, stood
  further right than PLAY's, ROLE's and SERVER's.

## omega-zero 2.4.1

- The LINK screen's rows are a settings list: up and down move between them, left and right
  change the one lit. PLAY, Local or Online, is on top for a GBA game on gpSP; Online is the
  cable's, so a game on the wireless adapter goes back to the cable for it.
- Online, the LINK screen has NAME, PASSWORD and SERVER under ROLE. A on NAME or PASSWORD types
  it on the keyboard, holding what is there now; SERVER picks the relay. They are the same as
  Settings > Gameplay > Online Play's.
- Online rooms can have a password, as RetroArch's do: a room hosted with one lets in only who
  gives it, and the rooms with one are listed to join, taking the password typed. A wrong or
  missing one says so.

## omega-zero 2.4.0: online play for gpSP

- GBA games on gpSP link online, with RetroArch running gpSP, with a GBA on a GB-Link adapter
  through its netplay bridge, and with another handheld on omega-zero: Pokémon trades and
  battles, Advance Wars. RetroArch's netplay is spoken as RetroArch 1.22 speaks it, in the mode
  it plays gpSP's link packets in, the core named gpSP and its version gpSP v1.0 as RetroArch
  names them.
- The LINK screen has VIA, Nearby or Online, on Y, for a GBA game on gpSP over the cable; the
  wireless adapter's games stay nearby, as GB-Link leaves them, a relay's delay being more than
  they take. Online, HOST opens a room through one of RetroArch's relays and puts it up in its
  lobby, saying who you are and through which relay while it waits; JOIN lists the rooms open on
  gpSP with no password, each host's name and their game, to pick one. Linked, it says with whom.
- Settings > Gameplay > Online Play: the Name the rooms show, typed on the keyboard (your
  RetroAchievements name, or RG SP, until one is typed), and the Relay a room is opened through:
  New York, Madrid, Sao Paulo or Singapore, Madrid to begin with.
- The in-game Run-Ahead row's hint says it is for gpSP, as Settings' does.

## omega-zero 2.3.5: Run-Ahead is gpSP's

- Run-Ahead runs on gpSP alone. mGBA answers as soon on its own, and had no time for a frame
  played twice: before it gave up on a game, its first presses held up frames and the sound. The
  game's menu shows Run-Ahead only for a game on gpSP, and Settings > Gameplay says it is for
  gpSP; Run-Ahead still steps aside on a gpSP game whose frames played again stop fitting.

## omega-zero 2.3.4: Run-Ahead's budget is what the screen waits for

- Run-Ahead's budget for a frame played again is 11 ms, not 14: the handheld waits 12 ms for a
  present's frame before it shows the one before again. mGBA's took 12 to 17 ms with its state
  kept every frame, late but mostly under 14, so it never gave up and still held up frames; now
  it does, after a few presses. gpSP's take 4 to 9 ms and keep Run-Ahead.

## omega-zero 2.3.3: Run-Ahead steps aside where it does not fit

- Run-Ahead times every frame it plays again, and gives up on a game when half of the latest,
  at least eight, ran over the 14 ms a frame is given: the game plays on as it would without it,
  and the log says so. On the H700 mGBA's frames played again took 15 to 22 ms, so with Run-Ahead
  on its games held up a frame at nearly every press rather than answering it sooner; gpSP's take
  4 to 9 ms, and keep it.

## omega-zero 2.3.2: gpSP starts every time, and Run-Ahead in the game's menu

- gpSP no longer crashes as a game starts. Its recompiler wants its code cache within the 128 MB
  an arm64 branch reaches, and it looked for a free block that close in a process that may have
  none: when it found none it went on with no cache at all, and the first block it translated
  was written through a null pointer. Now the cache is part of gpSP's own library, a block of
  its zeroed data made executable, always beside its code; and should it ever be missing, gpSP
  refuses the game rather than crash (`cores/gpsp/static-jit-cache.patch`). The core comes with
  the release's zip: Settings > Update brings omega-zero alone.
- The game's menu has Run-Ahead under GAMEPLAY, as Settings > Gameplay does, switched on or off
  without leaving the game. The PlayStation has none.

## omega-zero 2.3.1: run-ahead without the crackle, and START restarts

- Run-Ahead no longer crackles. It put the game back a frame after every frame it showed, and a
  core keeps part of its sound outside its states, so the sound broke sixty times a second. Now
  the game plays on as it always does, keeping a state of each frame, and only a change of
  buttons plays the frame before again with them: a press is still answered a frame sooner, and
  while the buttons hold the sound runs unbroken.
- Pressing START while POWER is held, before the hold powers off, restarts the handheld instead,
  the game saved first as a power-off saves it. START goes to neither the game nor a menu.

## omega-zero 2.3.0: run-ahead

- Settings > Gameplay has Run-Ahead, off to begin with. On, each present shows the frame after
  the one the game is at, played with the same buttons, so a press is answered a frame sooner:
  the game's own frame of lag is hidden. The game stays at its own frame, which its sound, its
  achievements, rewind and the states saved all come from. It costs the core a second frame a
  present, about 3 ms of a GBA game's 16.7 on the H700.
- It runs at normal speed only, never in fast-forward, rewinding or over a link, and never on the
  PlayStation, whose states are too big to keep one a frame. A core that will not save or load
  its state for it has it switched off for that game.
- The tests run on Linux, the render tests drawn by Mesa's surfaceless EGL on its software
  renderer, so CI no longer waits on a Mac to be free before a release goes out. A Mac still runs
  them as it did.
- A computer's own builds of the cores live in `vendor/host/`, apart from the console's in
  `vendor/`, which on Linux have the same names; `task core` fetches or builds them for a Linux PC
  as well as a Mac, and a Mac's old ones in `vendor/` are still found. On a computer with no sound
  device, omega-zero plays into a silent ring rather than none.

## omega-zero 2.2.2: the latency trace says where a press waits

- With `System/trace-latency.on` on the card, each press's line also says how long the core took
  over the frame that answered it, and the pace line every ten seconds how many ticks the
  emulator left unanswered, the longest frame the core took, and how long it waited for room in
  the sound ring. Without the file nothing is measured or written.
- A test drives the emulator as the handheld does and checks that a press set before a present's
  tick is in that present's frame.

## omega-zero 2.2.1: the holo sheen, on or off

- Settings > Labels has a Holo Sheen row, under Fetch Labels: A, left or right turns the rainbow
  on the cart picked off, and on again. It is on to begin with, and kept as it was set.
- Labels arriving from the workers are uploaded half as much at a time, two Game Boy Advance
  carts a frame rather than four, so a burst of them holds up a frame less.
- mGBA is built for the H700's Cortex-A53, as the other cores are. It comes with the release's
  zip: Settings > Update brings omega-zero alone.

## omega-zero 2.2.0: lighter on the handheld

- A cart's label, a menu's face or a toast drawn again at the size it was is written over its
  texture where it is, rather than the texture being made again: scrolling to carts whose labels
  are still arriving holds up fewer frames.
- Rewind's snapshots are written into the buffers the last ones left, rather than into new ones
  and then copied again, and the sound a frame makes trades buffers with the core rather than
  taking a new one each frame: less work on the emulator's thread while a game plays.
- omega-zero is built for the H700's Cortex-A53, as its cores already were.
- `task deploy:wifi` and `task deploy:device` keep the build they replace as
  `System/omega-zero.previous`, as Settings > Update does, and deploy:wifi no longer puts the
  console's password on sshpass's command line.
- Releases build faster: the cores are kept between releases that build them the same, and a
  release's push no longer runs the tests twice. Task and the Rust cache action are pinned.

## omega-zero 2.1.7: a quieter holo sheen, on the cart picked

- The holo sheen is subtler, its rainbow fainter and its band of light softer.
- Only the cart picked has it, fading in as it comes to the middle of the shelf: the carts
  beside it, and those scrolling past to a new one, have none. The shelf draws one more face
  over one cart rather than over every cart in sight, so it sways as smoothly as before.

## omega-zero 2.1.6: the holo sheen on the handheld, the IP on Network

- The holo sheen was drawn only over a cart drawn flat, never over one drawn as its model, as
  every cart on the handheld is: it is now drawn over the model's face too, and a little
  brighter where the light catches it, so it shows on a label's own art.
- Settings > Network says the handheld's address under the networks once it has one, IP
  192.168.1.20, over what to press for a scan until one is made.
- The save states' X DELETE is square at both ends, its pill's rounded end squared off as its
  word's box is.

## omega-zero 2.1.5: holo labels, X DELETE as a button

- The labels' glitter is gone for a holo sheen, as on a holographic Pokémon card: a faint
  rainbow over the label, and a brighter band of light that slides across it, on the diagonal,
  as the cart sways on the shelf. It is drawn over the cart in twelve frames, the one its sway
  faces each frame.
- The save states' X DELETE is a button as RETURN and LOAD are: X in a pill and DELETE big in
  the bar's font, on the bar's row between them.

## omega-zero 2.1.4: foil on the labels, parts that peek

- Every cart's label has a foil over it, as the holographic labels of Nintendo's own Pokémon
  paks do: the light breaks on it in small facets like shattered glass, each a little lighter
  or darker and faintly colored, a soft band of sheen crosses it on the diagonal, and here and
  there a glint. It is slight, so the label's art reads through it.
- A clear cart's clock chip, crystal, ROM and coin cell stand lower on the board, so only their
  tops and pins peek over a GBA cart's label.

## omega-zero 2.1.3: X DELETE fits the bar, toasts over it

- The save states' X DELETE stands on the kit's hint line, a SAVE tab and the key in its dark
  well, as tall as the bar and level with RETURN and LOAD, rather than bare on the game's
  screenshot.
- Over the save states, a toast (State deleted, State loaded and the rest) stands just above the
  bar rather than at the top, where it covered the SAVE STATES panel.

## omega-zero 2.1.2: delete save states in a game

- In a game's save states (MENU twice, or MENU > States), X asks whether to delete the save
  shown: a DELETE STATE panel says how old it is, and the bar turns to B CANCEL and A DELETE.
  A deletes it and its picture, and the next save shows, or the game once none are left; B, or
  X again, keeps it. The bar shows X DELETE between RETURN and LOAD. An Undo Save of the save
  deleted goes with it.

## omega-zero 2.1.1: Update installs on the card

A bug fix for Settings > Update.

- Update put the new omega-zero beside the program it was started as, which is the loader
  `launch_frontend.sh` starts it through, `/lib/ld-linux-aarch64.so.1`, and said CARD FULL when
  that read-only folder refused it. It now always replaces `System/omega-zero` on the card, and
  says CARD FULL only when the card is full; CARD READ-ONLY and WRITE FAILED say what else went
  wrong.
- What Update says, a check's answer or what went wrong, stays on its row until Settings closes;
  opened again, the row shows the version running. An update put in place still asks for its
  restart.

## omega-zero 2.1.0: clear carts show their board

A small update, the first released on its own: Settings > Update on the console fetches it.

- The parts on a clear cart's board keep some of their own color through the plastic: the gold
  contacts along the foot and the black chips read as such, not as more green. The clock's chip,
  its crystal, the ROM and the coin cell stand higher on the board, so more of them shows over
  a GBA cart's label.
- Releases are numbered for what they hold: a big feature release moves the middle number, a
  small update or a bug fix the last (`scripts/version.sh big` or `small`, or `task version:big`
  and `task version:small`, name the next one from this changelog's Unreleased section). The
  fork's releases start at 2.0.0; 1.2.0 and before are upstream's.
- CI names each failing test in an annotation anyone can read on the run.

## omega-zero 2.0.0: Slot's buttons, favorites, RetroAchievements and updates on the console

This fork's first release over omega-zero 1.2.0, everything it adds until now.

The buttons are Slot's again, a FAVORITES shelf stands first, and the LCD over a game can be
turned off.

- On the shelf MENU opens Settings, START picks the core (X still does too), and Y stars the cart
  or takes its star off. The bar says MENU SETTINGS.
- Starred carts stand on a FAVORITES shelf of their own, the first of the shelves, in name order,
  across every system. They are kept in `Config/favorites.txt`, one `gba/<name>` to a line, the
  file Slot writes, so a card that ran Slot keeps its favorites.
- A tap of MENU in a game opens MENU over it, the game paused and dimmed behind: Resume, Save
  State, Load State, States, Screen Filter, Color Correction and Exit Game. A second tap straight
  after still opens the save states, and holding MENU still ejects.
- Screen Filter, in Settings' CONFIGS and in MENU, draws a Game Boy or GBA game through the LCD it
  always had, a plain grid between its pixels, or nothing. SELECT+A and SELECT+B step through them
  in a game, as on Slot. It is kept as `screen_filter` in `omega-zero.state`.
- Slot's other settings, in two panels CONFIGS opens: GAMEPLAY holds Fast Forward Sound and
  Rumble, which stood in CONFIGS, then Load State on Insert, Save State on Eject, Rewind, Turbo
  Buttons, Frame Blending (Off, Mix, LCD Ghosting) and the Game Boy's Palette (Auto and mGBA's 48);
  SHELF holds Recents, Game Titles, the Clock's 12 or 24 hours and Lid Power Off. Fast Forward can
  be OFF. Frame Blending and the Palette are in MENU over a game too.
- RECENTS, once shown, is the first shelf: the last ten games put in, kept in
  `Config/recents.txt` as Slot keeps them. Game Titles names the cart picked under the top bar.
- Every favorite wears a gold star at its corner, on every shelf, and FAVORITES stands its carts
  by system, then by name.
- Holding POWER powers off at once, as on Slot: the POWER menu and its Restart are gone.
- MENU over a game is laid out as Slot's in-game menu: Resume; Undo Save and Undo Load for 30
  seconds after a save or a load; States while there are any; Settings, which opens Screen
  (Screen Filter, Palette, Color Correction, Frame Blending, Brightness, Blue Light), Gameplay
  (Fast Forward and the rest of GAMEPLAY) and Controls; and Exit Game. B steps back a page. The
  game is not dimmed under Screen, whose panel stands at the bottom, so each change shows at once.
  The menu comes up a moment after the tap, so a double tap goes straight to the save states.
  Turbo Buttons and Rewind switch in a game, not only at the next one.
- On a row of carts of different shapes, as FAVORITES and a SNES shelf are, a narrow cart beside
  a wide one no longer reaches into it or covers it: the carts in view stand the widest one's
  width apart, and the row is drawn from the outside in, the cart picked in front.
- RetroAchievements, through rcheevos 12.5 (MIT): with Settings > Gameplay > RetroAchievements
  on and an account in `Config/retroachievements.ini`, every Game Boy, Game Boy Color, GBA and
  SNES game is checked for achievements as it plays, each one earned said in a toast, with the
  game's progress when it starts. The password is swapped for the site's token on the first
  sign-in. Hardcore loads no state, rewinds nothing and picks up from no resume. omega-retro now
  keeps the memory map a core declares, which achievements read the game's memory by.
- Signing in to RetroAchievements on the keyboard: Settings > Gameplay > Account, A for the user
  name and then the password, as Labels signs in to ScreenScraper; signing in turns achievements
  on, and Y signs out and forgets the account.
- A cart's shell set in `Labels/cart_shell.txt`, the file Slot and Cart Studio write, is now
  drawn; `Labels/cart_shell.ini` still wins for a game both name.
- Labels are drawn for the carts in view first, on FAVORITES and RECENTS as on a system's shelf:
  a boot starts with the shelf in view, and a shelf or cart come into view moves its carts to the
  front of the labels still waiting.
- RetroAchievements has a panel of its own, GAMEPLAY's last row opening it: Achievements on or
  off, Account and Hardcore.
- MENU over a game: Settings > Achievements says whether RetroAchievements found the game, with
  the title and number it took the ROM for or why not, how many of its achievements are unlocked
  and their points, and lists every one of them, locked ones dim, with its description; and
  switches RetroAchievements and Hardcore. Hardcore switched on in a game restarts it.
- MENU over a game has Restart, which starts the game over from power on, through the core's
  `retro_reset`; achievements start watching again with it.
- A clear or glitter shell is clear: the board and the cart's hollow show through the plastic,
  and a GBA cart's board shows over its label too.
- A RetroAchievements sign-in the network refuses, as at a boot before Wi-Fi is up, is tried
  again after 5, 10, 20 and 40 seconds and then each minute; a wrong password is not. Signed in
  late, the game in play has its achievements loaded then.
- RetroAchievements offline: the site's answers are kept in `Config/retroachievements/cache/`,
  so a game played before signs in and loads with no network; an unlock earned offline is kept
  in `Config/retroachievements/pending.txt` and sent, with how long ago it was earned, the next
  time the site answers.
- Sliding from GAMEPLAY to ACHIEVEMENTS and back, the panel leaving keeps its own face: each
  options panel has a texture of its own.
- Clear shells are clearer, the plastic pale where nothing stands behind it, and show the board
  Pokémon Emerald's pak is built on: the flash, the clock's chip and crystal, the ROM under a coin
  cell, small parts, the maker's lettering, traces and the contacts. A GBA cart's board spans its
  hollow, wider than the label, so its edge no longer lines up with the label's well. Where no
  board stands behind the plastic, the shelf shows faintly through it.
- RetroAchievements moved out of GAMEPLAY to CONFIGS, under Labels, a row with only its ›; Fast
  Forward's speed moved from CONFIGS into GAMEPLAY to make room.
- GAMEPLAY › Emulators: each system's default core, kept in `Config/default_core.ini`, which every
  game not switched by hand runs on, and a row a system that puts the games switched by hand back
  on it. In the core picker Y puts the game back on the default, and picking the default keeps no
  core of its own for it.
- The boot animation is off unless SHELF › Boot Animation switches it on (`boot_animation`).
- L2 and R2 pressed together lock fast forward on, and off again; pressing R2 twice no longer
  does. Where a game has L2 and R2 of its own, it is SELECT+L2+R2.
- Going deeper, a screen comes in from the right, as Settings does from the shelf; going back,
  from the left.
- Brightness' three lowest steps dim the picture too, below where the backlight goes; from the
  fourth step up nothing changed.
- Settings › Update fetches the latest release from GitHub and puts its omega-zero in place,
  keeping the old one as `System/omega-zero.previous`, then restarts onto it. It always stands
  above About: on a 480-line screen Settings' modal reaches a pixel into the margin above it to
  hold GENERAL's six rows. A repository with no release yet says NO RELEASE YET, not NO
  NETWORK.
- GitHub Actions: the tests run on every push and pull request, and a push to main with a new
  version builds and publishes its release, with `omega-zero-aarch64` for Update.

## omega-zero 1.2.0

Supafaust runs SNES games, a game that takes the console down can no longer trap it at boot, and
labels take a quarter of the room and no longer hold the boot.

- SNES games run on Supafaust. Chosen with X, Supafaust took omega-zero down on a game's first
  frame and left the console on its boot screen: it forgets the defaults of its own options once
  a game has loaded, and read an empty one back. omega-zero now answers every option a core
  declares, with the core's own default where omega-zero sets none, as any libretro frontend does.
- A game whose core takes omega-zero down as it starts is no longer opened again at every boot.
  The next boot leaves it on the shelf, selected, rather than resume it, so the console can no
  longer get stuck on its boot screen over one game. That boot says so after the opening, on its
  terminal: which game went down, on which system and core, and how to try it another way. A, B
  or START goes on to the shelf once its prompt is up.
- When omega-zero goes down, the card keeps what it last said in `crash/omega-zero.log` and its
  whole memory as it went down in `crash/omega-zero.core.gz`, for a debugger. It starts again once
  the core is written, some seconds later. A crash within ten minutes of the last keeps the first
  core, and none is written when it would leave the card less than 512 MB.
- Labels take about a quarter of the room on the card. Once a label is cut to its cart, the
  label itself is shrunk to the smallest size that still covers every face its system draws it
  on, since no face is drawn bigger than that; until now each one was kept 600 pixels wide. Every
  cart looks as it did. Labels already on the card, or copied there by hand, are shrunk once in
  the background after the boot.
- Labels fetches each label at about two thirds of the width it did, so a sync downloads about
  half as much.
- The boot no longer reads any label before the shelf comes up. Every cart starts in its
  generated label and is drawn in its own on threads that stand back from the shelf and the
  game, the carts on screen first, a few a frame, while the opening plays.

## omega-zero 1.1.0

The SNES and the PlayStation join the Game Boys: their games run, and they stand on shelves of
their own, SNES carts and PlayStation discs modelled like the Game Boy carts.

- SNES games go in `Games/SNES` (`.sfc`, `.smc`). A game from the USA stands as the American SNES
  cart; one from Japan, Europe or anywhere else stands as the Super Famicom cart, as it was sold.
  The region comes from the ROM's header, a tag in the file name such as `(USA)` or `(Japan)`
  wins over it, and `cart_shell.ini` can set a cart's shape to `ntsc` or `sfc`.
- Two SNES cores, Snes9x and Supafaust, chosen per cart with X, as for the GBA's two. Snes9x is
  the default.
- PlayStation games go in `Games/PS1` as `.cue` with their `.bin`, `.chd`, `.pbp` or `.m3u`, also
  one folder down. They run on PCSX ReARMed, which carries its own BIOS; a real one in `BIOS/` is
  used when it is there.
- A PlayStation game stands on its shelf as its disc. A game on several discs is one entry, its
  discs stacked one behind another with a gap between them, and the whole stack goes down into
  the handheld. Files named `(Disc 1)`, `(Disc 2)` and so on are put together as one game, with
  a playlist made for them under `Config/playlists/PS1/`. In a game, SELECT+MENU opens DISC to
  put another disc in, and the disc in the drive is the one there when the game is resumed.
- In a SNES or PlayStation game, X, Y, L1 and R1 go to the game. A PlayStation game takes L2 and
  R2 too: fast-forward is SELECT+R2 held, and it has no rewind. The SNES keeps L2 rewind and R2
  fast-forward.
- The SNES picture is drawn at twice its size; the PlayStation's fills the screen at 4:3. A
  game made for 50 Hz runs at 50 Hz.
- Labels fetches SNES labels, and the label of each PlayStation disc.
- Snes9x is free for non-commercial use only; Supafaust and PCSX ReARMed are GPL-2.0. Their
  licences and source are in `System/licenses/`.

## omega-zero 1.0.1

The boot no longer waits on the labels: each one is cut to its cart once, as it is fetched.

- A card with hundreds of labels boots as quickly as one with none. Each label is cut to its
  cart's face once, right after Labels fetches it, and kept in `Labels/<system>/.cut/`; a boot
  draws the carts from those small cuts, on every core. Until now each boot decoded every
  full-size label before its first frame, and with a few hundred of them the boot logo stayed up
  long enough to look frozen. Labels already on the card, or copied there by hand, are cut once
  in the background after the boot, the carts on screen first, and wear a generated label until
  then.

## omega-zero 1.0.0

Labels fetch in the build you download: omega-zero now has its own ScreenScraper key.

- Labels, in Settings, fetches the scanned label of every cart that has none in the release
  build too. Until now a release carried no ScreenScraper developer key, so the screen said it
  could not reach ScreenScraper. You still sign in with your own ScreenScraper account.

## omega-zero 0.0.4

The slot under the shelf is gone: carts go down into the handheld, and the game comes on like a
tube TV.

- The slot under the shelf is gone: a cart goes into the handheld itself. From the middle of the
  shelf it rises a little, then is pulled down out of the bottom of the screen, and the game
  comes on as a tube TV does: a dot, a line across, then the picture opening white and fading to
  its colors. Leaving a game plays it backwards, and a cart the core turns away goes back out
  the same way under its warning sign.
- The carts stand in the middle between the top bar and the bottom bar, at their usual sizes. A
  Game Boy cart no longer grows on its way in.
- The shelf's system, GBA, GB or GBC, is in a pill between the bottom bar's buttons, always. It
  rises in as L1 or R1 changes shelf, and a letter jumped to with Up or Down shows in it for two
  seconds.
- Config/theme.txt's `recess` and `opening` colored only the slot and are no longer read.

## omega-zero 0.0.3

Settings in the style of Mega Man Zero's menus, with Network, Bluetooth, Theme and a POWER menu;
every screen drawn in the UI kit's 8/16-bit pixel art; carts as low-poly models drawn the way a
PlayStation drew 3D; and an opening after Mega Man X5's boot terminal at power-on.

- Everything around the shelf is on the menus' 2-pixel grid: the slot's edges and its scoop, the
  slot's name in the menus' type and the theme's dim color, the top bar's clock, figure and
  "ssh" (drawn bold the kit's way), and a generated label's title, now always Pixel Code at its
  own size. A cart the core turns away comes out under a pixel-art warning sign in the theme's
  color. The background drifts two pixels at a time, a refused cart shakes a whole pixel at a
  time, and the boot screen fades out in four steps.
- The save states, MENU ×2 in a game, are drawn in the menus' pixel art. The shelf's top bar
  stands over the screenshot in place of a dark strip of their own; a SAVE STATES panel at the
  top in the middle says how long ago the save shown was made, with a dot for each save under
  it, the one shown lit; and the bar along the bottom has B RETURN and A LOAD. Nothing over the
  screenshot is see-through any more.
- Save states only save and load: Y no longer deletes the save shown, and X no longer undoes the
  last save or load.
- `<omega-hints>` joins the UI kit: a screen's keys on one line of the kit, on a ground of their
  own, for where the bar's hints would sit on a picture.
- The link screen (SELECT + MENU in a game) is drawn in the menus' kit: the theme's backdrop, a
  LINK panel with ROLE (HOST or JOIN, Left and Right swap it) and MODE (CABLE or WIRELESS,
  SELECT switches it where the game can), what is happening as a note under them, and the
  bottom bar with RETURN and LINK, SELECT MODE and ◀▶ SWAP between them. The plug, its cable,
  the port, the wireless adapter, its radio arcs and the clicks of a plug going home are pixel
  art on the 2-pixel grid, the plug still the purple of the real cable. A link that fails lifts
  the plug out and shakes it a pixel either way instead of tilting it, and the arcs pulse in four
  steps.
- The carts are low-poly models drawn the way a PlayStation drew 3D: a face and a side for
  every cut of the outline, each lit on its own, corners that land on the 2-pixel grid as they
  turn, textures mapped without perspective, and color in 15 bits through the PlayStation's
  dither. The one you are on sways twenty degrees either way, seen from closer than before, so
  its side and the step under a GBA cart's grip show. The cart going into the slot and the core
  picker's lid are the same model. A cart is one draw instead of up to seventeen.
- The volume, brightness, blue light and rewind show as a gauge drawn like the menus: the
  level's name in a tab, then a cell for each step, lit as far as the level reaches, and its
  icon, on the 2-pixel grid in the colors of Settings > Theme, with no dark band behind it. It
  stands at the top of the screen, on the shelf just under the top bar, and fades out in four
  steps. What just happened shows the same way, a small panel titled SAVE STATE, LINK or COLOR
  over "State saved", "Link ended", "Correction on" and the rest.
- Fast forward's badge in the corner is a key cap holding ▶▶ and the speed, ×2 to ×6, lit
  while it is latched. A link's badge shows a link, lit while hosting and dark when joined, and
  broken once the other handheld is lost.
- The core picker is pixel art on the 2-pixel grid: the open cart in its own plastic, the board,
  the ROM chip marked with the game's title, the sockets and the chip, with outlines and flat
  colors. The title and the cores' names are in Pixel Code at its own size and spacing. The
  chip hops between the sockets a pixel at a time, level, and the shadows under it and under
  the lid are checker dither.
- About is a window like Settings, drawn in the menus' kit in place of the sticker. OMEGA-ZERO
  lists the version, the build (its commit, with -DIRTY after it for a build with changes not
  committed), the author, @oauramos, the handheld as BaseOS names it, and how full its
  battery is and whether it is charging. CREDITS under it says what omega-zero is made with and
  on, a line each. The barcode, the ANBERNIC wordmark and the made-up rating lines are gone.
- A bar along the bottom of the shelf: SELECT CONTROLS on the left, START SETTINGS on the
  right. The slot sits a bar higher to make room for it.
- Game Boy carts stand at 80% of their size on the shelf and grow to full size as they go into
  the slot.
- The handheld starts on an old PC's BIOS screen, after Award's, in place of the logo: the
  OmegaZero BIOS, "An Anbernic Ally", oauramos Software Inc., the H700, a memory test, BaseOS's
  Plug and Play Extension and Press START to enter SETTINGS, with the OmegaZero logo in 16
  colors where Award put its Energy Star. It is set in the opening's letters, where its
  terminal prints. `task bootlogos` renders it; `task bootlogos:logo` renders the old logo.
- An opening after Mega Man X5's NOM ENGINEER WORK SYSTEM boot screen, told about the handheld
  it runs on. omega-zero's first frames show the boot screen where the handheld drew it, and it
  fades to black. Then a terminal fades in, in X5's wide mint letters and its beeps: the model,
  the memory counted up, the H700, the Mali-G31, the battery and its charge, a login as root,
  `>omega -boot -a` typed out and three files read. After ten seconds it fades out and the shelf
  fades in. Any button cuts it short, and that press does nothing on the shelf. Once the
  shelf shows through, a press ends the opening at once and works as usual. POWER and the lid
  end it at once. A boot back into a game, or to the clock, cuts as before.
- START on the shelf opens Settings, a window in the style of Mega Man Zero's menus, in place of
  the old quick menu. CONFIGS holds Fast Forward (2X, 3X, 4X or 6X), Fast Forward Sound, Color
  Correction, Rumble and Labels; GENERAL holds Date & Time, Network, Theme and About.
- A row that Left and Right change shows ◀ ▶ while it is lit. A row that opens a screen ends
  in ›.
- A tap of SELECT on the shelf opens CONTROLS: what every button does, on the shelf and in a
  game, on one panel. SELECT held with another button works as before.
- The Wi-Fi screen is now Network, under Settings. Its NETWORK panel switches Wi-Fi, Network
  Time and SSH. AVAILABLE NETWORKS shows each network's signal, a padlock on those with a
  passphrase, and CONNECTED, JOINING or SAVED. Y forgets a saved network.
- Network looks for networks only when X is pressed, once each time, and the bar says X SCAN.
  Until then it lists the network joined and the saved ones, with a note to press X. It no
  longer scans every 12 seconds while it is open, which cost battery and, on the RG35XX SP,
  came before reboots that sometimes hung.
- Wi-Fi, Network Time and SSH are each ON or OFF, and Y on any of them opens its panel. Wi-Fi's
  shows the network joined, its signal, the handheld's address, `<name>.local` and the radio's
  MAC address. Network Time's shows whether a time server has set the clock, and the date, time
  and zone. SSH's shows how to log in from a computer: the address, `<name>.local`, user `root`,
  the password and port 22. SFTP uses the same login.
- SSH ON starts the SSH server and OFF stops it, leaving a login already made to carry on; the
  card remembers which.
- The first time omega-zero runs on a card whose `baseos.conf` sets no `ssh_password`, it gives
  root a password of six random digits, at once and in `baseos.conf`, so BaseOS keeps it. A
  password you set there yourself is kept.
- Cart Labels is no longer on the Wi-Fi screen: it is Labels, in Settings.
- Theme, Date & Time and Labels are panels over the background, and the passphrase
  keyboard is a window.
- In the menus the bottom bar says B RETURN and A CONFIRM. A screen's own keys sit in the middle
  of it: Y INFO and Y FORGET on Network, START FETCH and Y SIGN OUT on Labels. Between its two
  ends there is nothing but those keys, over the background.
- Every move between screens slides, over a background that keeps moving. Going into a screen,
  the one you leave goes out to the right and the new one comes in from the left; coming back is
  the mirror. Leaving the shelf, the top bar goes up, the carts sideways and the slot down.
  Settings, from the shelf, slides the other way round: the carts go out to the left as it comes
  in from the right, and it goes back out to the right. Inside Settings every screen slides the
  usual way.
- The menus, both bars and the slot take their colors from Settings > Theme > Color.
  Night is grey; Amber is Mega Man Zero's own colors.
- Theme is what Background was: the background's pattern, its motion and its color. It also
  picks the font of the bottom bar's big words, Bold or Thin.
- Restart no longer freezes the console after Settings > Network has been open. The RTL8821CS's
  Wi-Fi driver hung the kernel's shutdown when it had just gone into its power saving, as it does
  after scanning for networks, so the console stayed frozen until it was reset. omega-zero now
  lets go of the driver itself before a restart or power off: wpa_supplicant and the DHCP client
  stop, the interfaces go down, and the device is unbound from its driver.
- The top bar lights Wi-Fi and ssh within a second of a network being joined, and puts them out
  as quickly when it is lost. After boot they stayed dark until a menu was opened.
- Bluetooth, under Network in Settings, on handhelds that have it. Its screen switches it on and
  off and, while it is on, lists the devices paired, then those a look finds. A pairs with a new
  device and connects it, connects a paired one, or disconnects one connected; Y forgets a
  paired one. Settings names the device connected. The card remembers whether Bluetooth is on,
  bringing it up at boot, and the top bar lights its icon while it is. Pairing asks nothing on
  screen, which most gamepads and headphones take. Game sound over Bluetooth headphones and
  Bluetooth gamepads as controllers are still to come.
- The Bluetooth screen looks for devices only when asked: it opens on the paired devices and
  "Press X to look for devices.", and X SCAN looks for 12 seconds, saying "Looking for devices…"
  while the devices it finds join the list, which keeps them until the screen is left. Devices
  are listed by name: one found that gives none, most often a beacon nobody can pair with, is
  left out rather than shown by its address.
- Holding POWER opens POWER, a panel like the other menus over the background, with RESTART and
  POWER OFF and B RETURN and A CONFIRM on the bar; B goes back to where you were, a game
  included. It comes down from the top as the screen under it drops away, and goes back up. After
  a choice, in place of the black screen, a RESTART or POWER OFF panel comes down the same way and
  says "Restarting…" or "Turning off…" until the handheld goes down, and the bar sinks away.

### For developers

- `assets/ui/flow.html` walks every new screen with the slides the device draws, and is the
  reference they are built to. Keys stand in for the buttons, slow motion runs the slides five
  times slower, and the URL's hash picks the screen, color, panel size and any moment of a
  slide: `flow.html#screen=network&from=settings&t=0.5&color=amber&shot=1`.
- The storybook has three new components: `<omega-row>`, `<omega-list-row>` and `<omega-bar>`.
- And four for pages, which the site is now drawn with: `<omega-button>`, `<omega-screen>`, `<omega-card>`, `<omega-code>`.
- The kit is in Rust too, in `crates/omega-ui/src/kit/` (palette, pixel, modal, panel, action,
  row, list_row, bar, text, layout). `tests/suite/kit/` holds it to Chrome's screenshots of the
  HTML kit pixel for pixel; `make-refs.sh` takes them again.
- Each menu screen's input and drawing is a file of its own in `crates/omega-zero/src/screens/`,
  its faces are made in `frontend/sync_*.rs`, and `nav.rs` slides between them.
- `card/System/bluetooth.sh` drives the radio for omega-zero (up, down, status, scan on or off,
  pair, connect, disconnect, forget) and prints each device as a tab-separated line;
  `card/test-bluetooth.sh` tests it against fakes of BlueZ's tools.
- The daemons wifi.sh and bluetooth.sh leave running, and a dropbear omega-zero starts again,
  no longer hold the framebuffer open or share omega-zero's session and signals.
- Now that root's password is random, `task deploy:wifi` and `task log:wifi` log in with
  `CONSOLE_PASSWORD` or, without it, the first line of a git-ignored `.console-password` at the
  top of the repo.

## omega-zero 0.0.2

- A cart leaning half off the screen is drawn whole on every GPU: some drivers dropped it for a
  frame. Turning carts go through a shader of their own and everything else through the one it
  always had, so the shelf costs no more to draw than before carts turned.

### For developers

- `task deploy:wifi` builds omega-zero, copies it onto a console on the home network over SSH
  and reboots into it; `task log:wifi` prints its log. `PROFILE=device-dev` builds in seconds.
- Each crate's tests build as one binary, and the suite runs in about 42 s instead of 130 s.

## omega-zero 0.0.1

The first release, for the RG35XX SP and the other H700 handhelds BaseOS runs on.

### Every panel, natively

- omega-zero lays itself out for the panel it finds, from the model BaseOS names: 640x480 on
  the RG35XX SP instead of the RG SP's 720x480 picture shrunk to fit.
- On a 640x480 panel, GBA games fill the width (640x427) through a sharp scaler, over the
  console's body carrying the GAME BOY ADVANCE logo. Game Boy games stay at 3x through the LCD
  mask.
- Your own overlays: a `.png` the size of the screen in `Overlays/GBA`, `Overlays/GB` or
  `Overlays/GBC`, laid over the game. One that would cover the game is ignored.
- The boot logo is only ever replaced with one the size of the device's own. Logos ship for
  640x480, 720x480 and 720x720 panels.
- Rumble works on devices whose motor is the PMIC's `moto` pin rather than a force feedback
  node.
- Hosting a link works on devices whose Wi-Fi driver gives no second interface.
- A panel mounted on its side is turned in software (the RG28XX).
- `System/probe.sh` writes a hardware report, also from an empty `RUN_PROBE` file at boot, for
  device reports.

### Wi-Fi, SSH and labels

- Wi-Fi in the quick menu: switch it on, pick a network and type its passphrase on an
  on-screen keyboard. Networks are remembered in `Config/wifi.conf` and joined again at boot.
- Once joined, the Wi-Fi screen shows the address and name to reach the handheld over SSH and
  SFTP.
- Network Time keeps the clock right through BaseOS whenever Wi-Fi is joined.
- A link takes the radio over from home Wi-Fi and gives it back when it ends.
- Handhelds without Wi-Fi don't show the row.
- Cart Labels, on the Wi-Fi screen: sign in with your ScreenScraper account and fetch the
  scanned label of every cart that has none, from the ROM's own region first. Labels go on the
  shelf as they arrive. Yours are never replaced.

### A new look

- Every word on screen is in Pixel Code, a pixel font set on its own grid so it stays sharp.
- A top bar over the shelf: Wi-Fi, Bluetooth and ssh on the left, lit while they are up; the
  clock in the middle; the battery on the right.
- The shelf's background is yours to pick under START > Background: a grid, raised plates
  (riveted or not), dotted lines, a dithered grid, bits or a plain color, drifting or still, in
  eight colors, every pattern in the same 2x2 pixels as the words over it. A wallpaper on the
  card still works.
- The slot below the shelf is bigger: a cart slides into it at full size instead of shrinking.
- The quick menu scrolls when its rows outgrow the screen.
- On the shelf START opens the quick menu and X the core picker; MENU opens nothing there.
- The carts on the shelf are solid. The one you are on floats and sways ten degrees either way,
  showing its edge, and every cart leans into a scroll. It squares up as it slides into the
  slot or opens for the core picker.
- The boot logo is the OMEGA ZERO title in pixel art, edged in white, over the shelf's grid.
  Its source is `assets/logo/omega-zero-logo.html`; `task bootlogos` renders it for every
  panel, and `STYLE=smooth` renders the drawn-straight version instead.
