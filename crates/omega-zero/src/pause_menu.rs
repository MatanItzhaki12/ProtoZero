//! The menu a tap of MENU opens over a game, laid out as Slot's in-game menu and drawn in
//! omega-zero's kit. The game pauses behind it; the bar across the top, with the clock and the
//! battery, stands over the game as Slot's corners do; and a lone panel holds the page, the lit
//! row's description under its rows, with the kit's bar under it, B RETURN and A CONFIRM.
//!
//! - MENU: Resume; Undo Save and Undo Load, for 30 seconds after a save or a load; States, while
//!   the game has any; Game Hint (hint_menu.rs); Settings; Restart, which starts the game over
//!   from power on; and Exit Game, which saves a state and ejects the cart, but for a card with
//!   one cart.
//! - GAME HINT: where the player is and the next goals, from RetroAchievements, and Ask on
//!   Phone's QR code and Ask AI's answer, pages of their own.
//! - SETTINGS: Display, Gameplay, Achievements, for a system RetroAchievements reads, and
//!   Controls.
//! - DISPLAY, for the system being played: Screen Filter, the Game Boy's Palette, Colour
//!   Correction, Frame Blending, Brightness, Blue Light and a PSP game's Picture, as Settings'
//!   own DISPLAY holds them. The game is not dimmed behind it and
//!   the panel stands at the bottom, so every change shows on the game as it is made.
//! - GAMEPLAY: Fast Forward, Fast Forward Sound, Rewind, Turbo Buttons, Run-Ahead, Rumble, Load
//!   State on Insert and Save State on Eject, as Settings' GAMEPLAY, and a PSP game's Stick.
//! - ACHIEVEMENTS: whether RetroAchievements found the game, and the title it took it for; how
//!   many of its achievements are unlocked; every one of them, in a list of its own; and
//!   RetroAchievements and Hardcore switched on or off.
//! - CONTROLS: what each button does, as the shelf's CONTROLS shows it, for this system.
//!
//! B goes back a page, and from MENU back to the game, as MENU does from any page. The menu
//! comes up a moment after the tap that opens it, so a second tap straight after goes to the save
//! states without the menu flashing up between.

use omega_gfx::{out_h, out_w};
use omega_input::{Action, Btn, Millis};
use omega_store::{Core, Platform, RING_MAX};
use omega_ui::kit::layout::{page, screen_px};
use omega_ui::kit::palette::Palette;
use omega_ui::kit::panel::panel_face;
use omega_ui::kit::pixel::{quad, text_width};
use omega_ui::kit::row::{panel_height, row_face, row_rect, Row};
use omega_ui::{Draw, QuickValue, Toast, UndoFace};

use crate::app::{App, Phase};
use crate::options::OptionRow;
use crate::screens::lone::{
    fitted, notes, notes_height, over, rows_height, Lone, NOTE_GAP, NOTE_X,
};

/// How wide the panel is: the GAMEPLAY and SHELF panels' width.
pub const PANEL_W: u32 = crate::options::PANEL_W;

/// How dark the game is behind every page but DISPLAY.
const DIM: f32 = 0.55;

/// How long after the tap that opens it the menu comes up, as Slot's does: room for the second
/// tap of a double tap, which goes to the save states.
pub const MENU_REVEAL_MS: Millis = 180;

/// How long after a save or a load it can be undone, as on Slot.
pub const UNDO_GRACE_MS: Millis = 30_000;

/// How many of a game's achievements the list shows at once; the rest scroll by.
pub const LIST_SHOWN: usize = 6;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PausePage {
    Main,
    Settings,
    Screen,
    Gameplay,
    Controls,
    /// RetroAchievements: the game as it was found there, and the switches.
    Achievements,
    /// Every achievement of the game.
    List,
    /// The headphones connected: their noise control and battery.
    Headphones,
    /// The Wi-Fi networks in reach and saved, Y on Wi-Fi: A joins one.
    Networks,
    /// The Bluetooth devices paired and found, Y on Bluetooth: A pairs, connects or
    /// disconnects one.
    Devices,
    /// Game Hint: the ways to ask for a hint from the screen as it is.
    Hint,
    /// Ask on Phone's QR code, for the page the handheld serves.
    HintPhone,
    /// Ask AI's answer.
    HintAnswer,
}

impl PausePage {
    pub fn title(self) -> &'static str {
        match self {
            PausePage::Main => "MENU",
            PausePage::Settings => "SETTINGS",
            PausePage::Screen => "DISPLAY",
            PausePage::Gameplay => "GAMEPLAY",
            PausePage::Controls => "CONTROLS",
            PausePage::Achievements => "ACHIEVEMENTS",
            PausePage::List => "ALL ACHIEVEMENTS",
            PausePage::Headphones => "HEADPHONES",
            PausePage::Networks => "WI-FI",
            PausePage::Devices => "BLUETOOTH",
            PausePage::Hint => "GAME HINT",
            PausePage::HintPhone => "ASK ON PHONE",
            PausePage::HintAnswer => "AI HINT",
        }
    }

    /// Every row the page can have, top to bottom; a game shows those it has a use for.
    pub fn rows(self) -> &'static [PauseRow] {
        match self {
            PausePage::Main => &[
                PauseRow::Resume,
                PauseRow::UndoSave,
                PauseRow::UndoLoad,
                PauseRow::States,
                PauseRow::Hint,
                PauseRow::Settings,
                PauseRow::Headphones,
                PauseRow::Restart,
                PauseRow::ExitGame,
            ],
            // as Settings has them: Display, Gameplay, then what a game has besides
            PausePage::Settings => &[
                PauseRow::Screen,
                PauseRow::Gameplay,
                PauseRow::Achievements,
                PauseRow::Controls,
                PauseRow::Wifi,
                PauseRow::Bluetooth,
            ],
            // as Settings › Display and Settings › Gameplay have them, in the same order, and what
            // is this game's alone after: its picture, and the D-pad as its stick
            PausePage::Screen => &[
                PauseRow::ScreenFilter,
                PauseRow::Palette,
                PauseRow::ColourCorrection,
                PauseRow::Blending,
                PauseRow::Brightness,
                PauseRow::BlueLight,
                PauseRow::Borders,
                PauseRow::Picture,
                PauseRow::DsPicture,
                PauseRow::DsFulldex,
                PauseRow::DsScreens,
                PauseRow::SwapScreens,
            ],
            PausePage::Gameplay => &[
                PauseRow::FastForward,
                PauseRow::FastForwardSound,
                PauseRow::Rewind,
                PauseRow::Turbo,
                PauseRow::RunAhead,
                PauseRow::Rumble,
                PauseRow::LoadOnInsert,
                PauseRow::SaveOnEject,
                PauseRow::Stick,
                PauseRow::Cursor,
            ],
            PausePage::Achievements => &[
                PauseRow::Game,
                PauseRow::Progress,
                PauseRow::List,
                PauseRow::Cheevos,
                PauseRow::Hardcore,
            ],
            // what the headphones have, the networks and devices, and what the hint knows:
            // `App::pause_rows`
            PausePage::Headphones
            | PausePage::Networks
            | PausePage::Devices
            | PausePage::Hint
            | PausePage::HintPhone
            | PausePage::HintAnswer => &[],
            // the game's own achievements, one row each
            PausePage::Controls | PausePage::List => &[],
        }
    }

    /// The page B goes back to, and the row it comes back to there; none from MENU.
    pub fn parent(self) -> Option<(PausePage, PauseRow)> {
        match self {
            PausePage::Main => None,
            PausePage::Settings => Some((PausePage::Main, PauseRow::Settings)),
            PausePage::Screen => Some((PausePage::Settings, PauseRow::Screen)),
            PausePage::Gameplay => Some((PausePage::Settings, PauseRow::Gameplay)),
            PausePage::Controls => Some((PausePage::Settings, PauseRow::Controls)),
            PausePage::Achievements => Some((PausePage::Settings, PauseRow::Achievements)),
            PausePage::List => Some((PausePage::Achievements, PauseRow::List)),
            PausePage::Headphones => Some((PausePage::Main, PauseRow::Headphones)),
            PausePage::Networks => Some((PausePage::Settings, PauseRow::Wifi)),
            PausePage::Devices => Some((PausePage::Settings, PauseRow::Bluetooth)),
            PausePage::Hint => Some((PausePage::Main, PauseRow::Hint)),
            PausePage::HintPhone => Some((PausePage::Hint, PauseRow::HintPhone)),
            PausePage::HintAnswer => Some((PausePage::Hint, PauseRow::HintAi)),
        }
    }
}

/// A row of the menu.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PauseRow {
    Resume,
    UndoSave,
    UndoLoad,
    States,
    Settings,
    ExitGame,
    Screen,
    Gameplay,
    Controls,
    ScreenFilter,
    Palette,
    ColourCorrection,
    Blending,
    Brightness,
    BlueLight,
    FastForward,
    FastForwardSound,
    Rewind,
    Turbo,
    RunAhead,
    Rumble,
    LoadOnInsert,
    SaveOnEject,
    Restart,
    Achievements,
    /// Whether RetroAchievements found the game.
    Game,
    /// How many of its achievements are unlocked.
    Progress,
    List,
    Cheevos,
    Hardcore,
    /// The game's achievement at this place in the list.
    Achievement(usize),
    /// omega-zero's border round a picture that leaves the screen bare, as Settings has it.
    Borders,
    /// A PSP game's picture: Fit, Actual or Stretch, for this game.
    Picture,
    /// A DS game's picture: Integer, Fit or Stretch, for this game (R2 steps it too).
    DsPicture,
    /// A PSP game's D-pad as the stick: held L2, toggled by L2, or never, for this game.
    Stick,
    /// Fulldex on or off, for a DS game it has layouts for: its screens laid out as one.
    DsFulldex,
    /// A DS game's screens laid out on the one where Fulldex does not: Focus, Picture in
    /// Picture, Stacked or Side by Side, for this game.
    DsScreens,
    /// A DS game's other screen made the large one, as SELECT+Y does.
    SwapScreens,
    /// A DS game's touch cursor: held L2 or toggled by it, for this game.
    Cursor,
    /// The headphones connected: opens their page.
    Headphones,
    /// Wi-Fi and Bluetooth, on or off; Y lists the networks or the devices.
    Wifi,
    Bluetooth,
    /// A network of WI-FI's list, by its place in it.
    Network(u16),
    /// A device of BLUETOOTH's list, by its place in it.
    Device(u16),
    /// A row of the headphones' page.
    Hp(crate::headphones_menu::HpRow),
    /// MENU's way into GAME HINT, and its rows: asking on the phone or of an AI.
    Hint,
    HintPhone,
    HintAi,
}

impl PauseRow {
    pub fn label(self) -> &'static str {
        match self {
            PauseRow::Resume => "Resume",
            PauseRow::UndoSave => "Undo Save",
            PauseRow::UndoLoad => "Undo Load",
            PauseRow::States => "States",
            PauseRow::Settings => "Settings",
            PauseRow::ExitGame => "Exit Game",
            PauseRow::Screen => "Display",
            PauseRow::Gameplay => "Gameplay",
            PauseRow::Controls => "Controls",
            PauseRow::ScreenFilter => "Screen Filter",
            PauseRow::Palette => "Game Boy Palette",
            PauseRow::ColourCorrection => "Color Correction",
            PauseRow::Blending => "Frame Blending",
            PauseRow::Brightness => "Brightness",
            PauseRow::BlueLight => "Blue Light Filter",
            PauseRow::Borders => "Borders",
            PauseRow::FastForward => "Fast Forward",
            PauseRow::FastForwardSound => "Fast Forward Sound",
            PauseRow::Rewind => "Rewind",
            PauseRow::Turbo => "Turbo Buttons",
            PauseRow::RunAhead => "Run-Ahead",
            PauseRow::Picture => "PSP Screen",
            PauseRow::DsPicture => "DS Picture",
            PauseRow::Stick => "D-Pad as Stick",
            PauseRow::DsFulldex => "Fulldex",
            PauseRow::DsScreens => "DS Screens",
            PauseRow::SwapScreens => "Swap Screens",
            PauseRow::Cursor => "Touch Cursor",
            PauseRow::Headphones => "Headphones",
            PauseRow::Wifi => "Wi-Fi",
            PauseRow::Bluetooth => "Bluetooth",
            // named by the network's or the device's own name
            PauseRow::Network(_) | PauseRow::Device(_) => "",
            PauseRow::Hp(row) => row.label(),
            PauseRow::Rumble => "Rumble",
            PauseRow::LoadOnInsert => "Load State on Insert",
            PauseRow::SaveOnEject => "Save State on Eject",
            PauseRow::Restart => "Restart",
            PauseRow::Achievements => "Achievements",
            PauseRow::Game => "Game",
            PauseRow::Progress => "Unlocked",
            PauseRow::List => "View All",
            PauseRow::Cheevos => "RetroAchievements",
            PauseRow::Hardcore => "Hardcore",
            // named by the achievement's own title
            PauseRow::Achievement(_) => "",
            PauseRow::Hint => "Game Hint",
            // their values the chat app and the service, which Left and Right pick
            PauseRow::HintPhone => "Ask on Phone",
            PauseRow::HintAi => "Ask AI",
        }
    }

    /// What the row does, in the line under the rows while it is lit.
    pub fn note(self) -> &'static str {
        match self {
            PauseRow::Resume => "Back to the game",
            PauseRow::UndoSave => "Take back the state just saved",
            PauseRow::UndoLoad => "Back to before the state loaded",
            PauseRow::States => "This game's save states",
            PauseRow::Settings => "Screen, gameplay and controls",
            PauseRow::ExitGame => "Save a state and eject the cart",
            PauseRow::Screen => "How this system's games look",
            PauseRow::Gameplay => "Fast forward, rewind and more",
            PauseRow::Controls => "What every button does",
            PauseRow::ScreenFilter => "LCD, a grid between pixels or none",
            PauseRow::Palette => "Original Game Boy games only",
            PauseRow::ColourCorrection => "Colors as the old screens had",
            PauseRow::Blending => "Smooths flicker; ghosting is mGBA's",
            PauseRow::Brightness => "SELECT+Up and Down do this too",
            PauseRow::BlueLight => "Warms the picture for the dark",
            PauseRow::Borders => "A little console round a smaller picture",
            PauseRow::FastForward => "The top speed while R2 is held",
            PauseRow::FastForwardSound => "Sound while fast-forwarding",
            PauseRow::Rewind => "Hold L2 to go back",
            PauseRow::Turbo => "Hold X and Y for turbo A and B",
            PauseRow::RunAhead => "A frame sooner on gpSP",
            PauseRow::Picture => "For this game: Fit fills the width",
            PauseRow::DsPicture => "For this game: Integer keeps pixels even; R2 too",
            PauseRow::Stick => "For this game: L2 makes the D-pad the stick",
            PauseRow::DsFulldex => "For this game: its two screens as one",
            PauseRow::DsScreens => "For this game: how both show without Fulldex",
            PauseRow::SwapScreens => "SELECT+Y does this too",
            PauseRow::Cursor => "For this game: L2 touches with the D-pad and A",
            PauseRow::Headphones => "Noise control and battery",
            PauseRow::Wifi => "A switches it, Y lists networks",
            PauseRow::Bluetooth => "A switches it, Y lists devices",
            PauseRow::Network(_) => "A joins it; a new one with a password, in Settings",
            PauseRow::Device(_) => "A pairs, connects or disconnects it; X looks again",
            PauseRow::Hp(row) => row.note(),
            PauseRow::Rumble => "For games with a rumble pak",
            PauseRow::LoadOnInsert => "A picks up where you left off",
            PauseRow::SaveOnEject => "Ejecting saves where you were",
            PauseRow::Restart => "Start the game over from power on",
            PauseRow::Achievements => "This game on RetroAchievements",
            PauseRow::List => "Every achievement in this game",
            PauseRow::Cheevos => "Switched on, it starts with the next game",
            PauseRow::Hardcore => "Switching it on restarts the game",
            PauseRow::Hint => "An AI looks at your screen and says what to do next",
            // said in the game's own words: see pause_note and `App::hint_note`
            PauseRow::Game
            | PauseRow::Progress
            | PauseRow::Achievement(_)
            | PauseRow::HintPhone
            | PauseRow::HintAi => "",
        }
    }

    /// A opens a page or does what the row says: the row ends in a › where it opens a page.
    pub fn opens(self) -> bool {
        matches!(
            self,
            PauseRow::Settings
                | PauseRow::Screen
                | PauseRow::Gameplay
                | PauseRow::Controls
                | PauseRow::Achievements
                | PauseRow::List
                | PauseRow::Headphones
                | PauseRow::Hint
                | PauseRow::HintPhone
                | PauseRow::HintAi
        )
    }

    /// Left and Right change what the row is set to: it has ◀ ▶ round its value. The rows that
    /// only say something do not.
    fn steps(self) -> bool {
        !matches!(
            self,
            PauseRow::Game
                | PauseRow::Progress
                | PauseRow::Achievement(_)
                | PauseRow::Network(_)
                | PauseRow::Device(_)
        ) && !matches!(self, PauseRow::Hp(row) if !row.steps())
    }

    /// The page A opens on the row.
    fn child(self) -> Option<PausePage> {
        Some(match self {
            PauseRow::Settings => PausePage::Settings,
            PauseRow::Screen => PausePage::Screen,
            PauseRow::Gameplay => PausePage::Gameplay,
            PauseRow::Controls => PausePage::Controls,
            PauseRow::Achievements => PausePage::Achievements,
            PauseRow::List => PausePage::List,
            PauseRow::Headphones => PausePage::Headphones,
            PauseRow::Hint => PausePage::Hint,
            _ => return None,
        })
    }
}

/// The menu while it is open: the page, the row the cursor is on, and when it was opened.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct PauseMenu {
    pub page: PausePage,
    pub row: PauseRow,
    pub opened: Millis,
}

/// A save or a load that can still be taken back: the game it was in, and what undoes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PendingUndo {
    /// The state saved, by its stamp, and the oldest state the save pushed out of the ring.
    Save {
        stem: String,
        stamp: String,
        evicted: Option<(String, Vec<u8>, Vec<u8>)>,
    },
    /// The game as it was before the load.
    Load { stem: String, prior: Vec<u8> },
}

/// One row as the panel shows it: its name, its value, ◀ ▶ round a value that steps, and dim
/// for an achievement not yet unlocked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PauseLine {
    pub row: PauseRow,
    pub label: String,
    pub value: Option<String>,
    pub carets: bool,
    pub dim: bool,
}

impl PauseLine {
    pub fn of(row: PauseRow, value: Option<&str>) -> PauseLine {
        PauseLine {
            row,
            label: row.label().to_string(),
            value: value.map(str::to_string),
            carets: value.is_some() && row.steps(),
            dim: false,
        }
    }
}

/// What the panel shows: its title, its rows, the lit one, and the lit row's description on
/// as many lines as the page keeps for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PauseView {
    pub title: &'static str,
    pub lines: Vec<PauseLine>,
    pub lit: usize,
    pub note: String,
    pub note_lines: usize,
    /// AI HINT's answer, the lines in view as the panel wraps them, in place of the note.
    pub answer: Option<Vec<String>>,
    /// ASK ON PHONE's QR code, under the rows.
    pub qr: Option<crate::hint::Qr>,
}

/// The panel in `pal`: a row a line, the lit one under the cursor, the ◀ ▶ round a value that
/// steps and a › on a row that opens a page, and the lit row's description under them.
pub fn pause_panel_face(view: &PauseView, pal: &Palette) -> UndoFace {
    let rows_h = rows_height(view.lines.len());
    let qr_h = view.qr.as_ref().map_or(0, |qr| qr_side(qr) + QR_GAP);
    let held = rows_h + qr_h;
    let lines = view.note_lines.max(1);
    let mut panel = panel_face(
        PANEL_W,
        panel_height(held + notes_height(lines)),
        view.title,
        true,
        pal,
    );
    if let Some(qr) = &view.qr {
        let [wx, wy, ww, _] = panel.well;
        let side = qr_side(qr);
        draw_qr(
            &mut panel.face,
            qr,
            wx + ww.saturating_sub(side) / 2,
            wy + rows_h + QR_GAP / 2,
        );
    }
    for (i, line) in view.lines.iter().enumerate() {
        let [x, y, w, _] = row_rect(panel.well, i as u32);
        // an achievement's title is cut short to leave its value room
        let label = match line.row {
            PauseRow::Achievement(_) => {
                let value = line.value.as_deref().map_or(0, text_width);
                fitted(&line.label, w.saturating_sub(value + 16))
            }
            _ => line.label.clone(),
        };
        let row = Row {
            label: &label,
            value: line.value.as_deref(),
            lit: i == view.lit,
            carets: line.carets,
            opens: line.row.opens(),
            dim: line.dim,
            caret_room: false,
        };
        over(&mut panel.face, &row_face(w, &row, pal), x, y);
    }
    let room = panel.well[2].saturating_sub(NOTE_X);
    let said = match &view.answer {
        Some(answer) => answer.clone(),
        None => wrapped(&view.note, room, lines),
    };
    notes(&mut panel, &said, held + NOTE_GAP, pal);
    panel.face
}

/// How many art pixels a QR code's module takes each way: two, so a phone reads it off the
/// screen from a hand's width away.
const QR_PX: u32 = 2;
/// The light border round the code, in modules, which a reader needs to find it.
const QR_QUIET: u32 = 3;
/// The room above and below the code.
const QR_GAP: u32 = 4;

/// How wide and tall a QR code is drawn, its border and all, in art pixels.
fn qr_side(qr: &crate::hint::Qr) -> u32 {
    (qr.size + 2 * QR_QUIET) * QR_PX
}

/// `qr` drawn on `face` from `(x, y)`: black on white whatever the palette, as a phone reads best.
fn draw_qr(face: &mut UndoFace, qr: &crate::hint::Qr, x: u32, y: u32) {
    let side = qr_side(qr) as i32;
    let (x, y) = (x as i32, y as i32);
    omega_ui::kit::pixel::fill(face, [x, y, side, side], [255, 255, 255]);
    let at = (QR_QUIET * QR_PX) as i32;
    for my in 0..qr.size {
        for mx in 0..qr.size {
            if qr.at(mx, my) {
                let px = [
                    x + at + (mx * QR_PX) as i32,
                    y + at + (my * QR_PX) as i32,
                    QR_PX as i32,
                    QR_PX as i32,
                ];
                omega_ui::kit::pixel::fill(face, px, [0, 0, 0]);
            }
        }
    }
}

/// How wide a note's line may run in the panel's well, in art pixels.
pub fn note_room() -> u32 {
    static ROOM: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *ROOM.get_or_init(|| {
        let pal = omega_ui::kit::palette::palette(0);
        let panel = panel_face(PANEL_W, panel_height(notes_height(1)), "", true, pal);
        panel.well[2].saturating_sub(NOTE_X)
    })
}

/// `text` wrapped to `room` art pixels a line, each of its paragraphs on lines of its own.
pub fn wrapped_all(text: &str, room: u32) -> Vec<String> {
    text.lines()
        .flat_map(|para| wrapped(para, room, usize::MAX))
        .collect()
}

/// `text` in at most `lines` lines `room` art pixels across, word by word; what does not fit
/// the last is cut short with an ellipsis as the note is drawn.
fn wrapped(text: &str, room: u32, lines: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut words = text.split_whitespace().peekable();
    while let Some(word) = words.next() {
        let mut line = word.to_string();
        if out.len() + 1 == lines {
            for rest in words.by_ref() {
                line = format!("{line} {rest}");
            }
        } else {
            while let Some(next) = words.peek() {
                let longer = format!("{line} {next}");
                if text_width(&longer) > room {
                    break;
                }
                line = longer;
                words.next();
            }
        }
        out.push(line);
    }
    out
}

fn step<T: Copy + PartialEq>(items: &[T], at: T, right: bool) -> T {
    let n = items.len();
    let i = items.iter().position(|x| *x == at).unwrap_or(0);
    items[if right { (i + 1) % n } else { (i + n - 1) % n }]
}

impl App {
    fn handheld(&self) -> bool {
        matches!(self.platform, Platform::Gba | Platform::Gb | Platform::Gbc)
    }

    /// The rows `page` shows for the game in play, as Slot hides those it has no use for.
    pub fn pause_rows(&self, page: PausePage) -> Vec<PauseRow> {
        let undo = self.undo_offer();
        page.rows()
            .iter()
            .copied()
            .filter(|r| match r {
                PauseRow::UndoSave => matches!(undo, Some(PendingUndo::Save { .. })),
                PauseRow::UndoLoad => {
                    matches!(undo, Some(PendingUndo::Load { .. })) && self.may_load_state()
                }
                PauseRow::States => !self.link_active() && !self.entries().is_empty(),
                PauseRow::Hint => self.seated_cart().is_some(),
                PauseRow::ExitGame => !self.single_cart(),
                PauseRow::ScreenFilter | PauseRow::Blending => self.handheld(),
                PauseRow::ColourCorrection => self.platform.colour_correction(),
                PauseRow::Palette => self.platform == Platform::Gb && self.core == Core::Mgba,
                PauseRow::Rewind => self.platform.rewinds(),
                PauseRow::FastForward => self.platform.fast_forwards(),
                PauseRow::Turbo => self.platform.turbo_xy(),
                // gpSP's alone: run-ahead is for no other core
                PauseRow::RunAhead => self.core == Core::Gpsp,
                PauseRow::Picture | PauseRow::Stick => self.platform == Platform::Psp,
                PauseRow::DsPicture => self.platform == Platform::Nds,
                // a system whose picture fills the screen has no border to switch
                PauseRow::Borders => omega_ui::border_colour(self.platform).is_some(),
                PauseRow::DsScreens | PauseRow::SwapScreens | PauseRow::Cursor => {
                    self.platform == Platform::Nds
                }
                PauseRow::DsFulldex => self.platform == Platform::Nds && self.ds_has_fulldex(),
                PauseRow::Headphones => self.headphones_kind().is_some(),
                PauseRow::Wifi => self.wifi.present(),
                PauseRow::Bluetooth => self.bluetooth.present(),
                PauseRow::Restart => !self.link_active(),
                PauseRow::Achievements => crate::achievements::console_of(self.platform).is_some(),
                PauseRow::Progress | PauseRow::List => {
                    self.achievements_found().is_some_and(|s| s.total > 0)
                }
                _ => true,
            })
            .chain(match page {
                PausePage::List => (0..self.cheevos.list.len())
                    .map(PauseRow::Achievement)
                    .collect(),
                PausePage::Headphones => self
                    .headphones_rows()
                    .into_iter()
                    .map(PauseRow::Hp)
                    .collect(),
                PausePage::Networks => (0..self.wifi.entries().len().min(u16::MAX as usize))
                    .map(|i| PauseRow::Network(i as u16))
                    .collect(),
                PausePage::Devices => (0..self.bluetooth.entries().len().min(u16::MAX as usize))
                    .map(|i| PauseRow::Device(i as u16))
                    .collect(),
                PausePage::Hint => self.hint_rows(),
                _ => Vec::new(),
            })
            .collect()
    }

    pub fn pause_menu_open(&self) -> bool {
        self.pause_menu.is_some()
    }

    /// The menu once it has come up: a moment after the tap that opened it.
    pub fn pause_menu_shown(&self) -> Option<PauseMenu> {
        self.pause_menu
            .filter(|m| self.now().saturating_sub(m.opened) >= MENU_REVEAL_MS)
    }

    /// A tap of MENU in a game: the menu over it, on MENU's first row.
    pub(crate) fn open_pause_menu(&mut self) {
        if !matches!(self.phase, Phase::Playing { .. }) || self.screen < 1.0 {
            return;
        }
        self.pause_menu = Some(PauseMenu {
            page: PausePage::Main,
            row: PauseRow::Resume,
            opened: self.now(),
        });
    }

    pub(crate) fn close_pause_menu(&mut self) {
        self.pause_menu = None;
        self.forget_hint();
    }

    /// The menu's page while it is up, for the CONTROLS panel's sync.
    pub fn pause_page(&self) -> Option<PausePage> {
        self.pause_menu_shown().map(|m| m.page)
    }

    /// What `row` is set to, for a row with a value.
    fn pause_value(&self, row: PauseRow) -> Option<String> {
        let s = &self.state;
        Some(match row {
            PauseRow::ScreenFilter => QuickValue::filter(s.screen_filter).text().to_string(),
            PauseRow::ColourCorrection => QuickValue::flag(s.colour_correction).text().to_string(),
            PauseRow::Palette => self.option_text(OptionRow::Palette),
            PauseRow::Blending => self.option_text(OptionRow::Blending),
            PauseRow::Brightness => s.brightness.to_string(),
            PauseRow::BlueLight => match s.blue_light {
                0 => "OFF".to_string(),
                n => n.to_string(),
            },
            PauseRow::FastForward => QuickValue::speed(s.ff_speed)?.text().to_string(),
            PauseRow::FastForwardSound => self.option_text(OptionRow::FastForwardSound),
            PauseRow::Rewind => self.option_text(OptionRow::Rewind),
            PauseRow::Turbo => self.option_text(OptionRow::Turbo),
            PauseRow::RunAhead => self.option_text(OptionRow::RunAhead),
            PauseRow::Borders => self.option_text(OptionRow::Borders),
            PauseRow::Picture | PauseRow::DsPicture => {
                self.video_mode.word_for(self.platform).to_string()
            }
            PauseRow::Stick | PauseRow::Cursor => match self.stick_now() {
                crate::input::Stick::HoldL2 => "HOLD L2",
                crate::input::Stick::ToggleL2 => "PRESS L2",
                crate::input::Stick::Off => "OFF",
            }
            .to_string(),
            PauseRow::DsFulldex => on_off(self.ds_arrangement().fulldex),
            PauseRow::DsScreens => self.ds_arrangement().layout.word().to_string(),
            PauseRow::SwapScreens => "SELECT+Y".to_string(),
            PauseRow::Hp(row) => self.headphones_value(row),
            PauseRow::Wifi => on_off(self.wifi.enabled()),
            PauseRow::Bluetooth => on_off(self.bluetooth.enabled()),
            PauseRow::Network(i) => {
                use crate::wifi_screen::EntryState;
                match self.wifi.entries().get(usize::from(i))?.state {
                    EntryState::Joined => "JOINED",
                    EntryState::Joining => "JOINING",
                    EntryState::Saved => "SAVED",
                    EntryState::New => "",
                }
                .to_string()
            }
            PauseRow::Device(i) => {
                use crate::bluetooth_screen::DeviceState;
                match self.bluetooth.entries().get(usize::from(i))?.state {
                    DeviceState::Connected => "CONNECTED",
                    DeviceState::Connecting => "CONNECTING",
                    DeviceState::Pairing => "PAIRING",
                    DeviceState::Paired => "PAIRED",
                    DeviceState::Found => "",
                }
                .to_string()
            }
            PauseRow::Rumble => self.option_text(OptionRow::Rumble),
            PauseRow::LoadOnInsert => self.option_text(OptionRow::LoadOnInsert),
            PauseRow::SaveOnEject => self.option_text(OptionRow::SaveOnEject),
            PauseRow::Cheevos => self.option_text(OptionRow::Cheevos),
            PauseRow::Hardcore => self.option_text(OptionRow::Hardcore),
            PauseRow::Game => self.achievements_game().0,
            PauseRow::Progress => {
                let s = self.achievements_found()?;
                format!("{}/{}", s.unlocked, s.total)
            }
            PauseRow::Achievement(i) => {
                let a = self.cheevos.list.get(i)?;
                match (a.unlocked, a.progress.is_empty()) {
                    (true, _) => "UNLOCKED".to_string(),
                    (false, false) => a.progress.clone(),
                    (false, true) => "LOCKED".to_string(),
                }
            }
            PauseRow::HintPhone | PauseRow::HintAi => return self.hint_value(row),
            _ => return None,
        })
    }

    /// What the lit row's note says: what the row does, or for RetroAchievements' rows what the
    /// site said.
    fn pause_note(&self, row: PauseRow) -> String {
        match row {
            PauseRow::Game => self.achievements_game().1,
            PauseRow::Progress => match self.achievements_found() {
                Some(s) => format!("{} of {} points", s.points_unlocked, s.points_total),
                None => String::new(),
            },
            PauseRow::Achievement(i) => match self.cheevos.list.get(i) {
                Some(a) => format!("{} ({} points)", a.description, a.points),
                None => String::new(),
            },
            row => self
                .hint_note(row)
                .unwrap_or_else(|| row.note().to_string()),
        }
    }

    /// What the panel shows, once the menu is up; CONTROLS has a panel of its own.
    pub fn pause_view(&self) -> Option<PauseView> {
        let menu = self.pause_menu_shown()?;
        if menu.page == PausePage::Controls {
            return None;
        }
        let rows = self.pause_rows(menu.page);
        let lit = rows.iter().position(|r| *r == menu.row).unwrap_or(0);
        // the list scrolls, the lit row kept in the middle of the window where it can be
        let (from, shown, note_lines) = match menu.page {
            PausePage::List => {
                let from = lit
                    .saturating_sub(LIST_SHOWN / 2)
                    .min(rows.len().saturating_sub(LIST_SHOWN));
                (from, LIST_SHOWN, 2)
            }
            PausePage::Hint => (0, rows.len(), 3),
            PausePage::HintPhone => (0, 0, 2),
            PausePage::HintAnswer => (0, 0, crate::hint_menu::ANSWER_LINES),
            _ => (0, rows.len(), 1),
        };
        Some(PauseView {
            title: menu.page.title(),
            lines: rows
                .iter()
                .skip(from)
                .take(shown)
                .map(|&row| {
                    let value = self.pause_value(row);
                    let mut line = PauseLine::of(row, value.as_deref());
                    if let PauseRow::Achievement(i) = row {
                        let a = &self.cheevos.list[i];
                        line.label.clone_from(&a.title);
                        line.dim = !a.unlocked;
                    }
                    if let Some(name) = self.listed_name(row) {
                        line.label = name;
                    }
                    line.dim |= self.hint_dim(row);
                    line
                })
                .collect(),
            lit: lit - from,
            note: match menu.page {
                PausePage::HintPhone => match &self.hint.qr {
                    Some((chat, _)) => format!(
                        "Scan it with your phone on this Wi-Fi: the screenshot and the question, \
                         ready to paste into {}",
                        chat.name()
                    ),
                    None => String::new(),
                },
                _ => rows
                    .get(lit)
                    .map(|r| self.pause_note(*r))
                    .unwrap_or_default(),
            },
            note_lines,
            answer: (menu.page == PausePage::HintAnswer).then(|| {
                self.answer_lines()
                    .into_iter()
                    .skip(self.hint.scroll)
                    .take(crate::hint_menu::ANSWER_LINES)
                    .collect()
            }),
            qr: match menu.page {
                PausePage::HintPhone => self.hint.qr.as_ref().map(|(_, qr)| qr.clone()),
                _ => None,
            },
        })
    }

    /// AI HINT's answer as the panel wraps it, every line.
    fn answer_lines(&self) -> Vec<String> {
        wrapped_all(&self.hint_answer_text(), note_room())
    }

    pub(crate) fn pause_input(&mut self, action: Action) {
        let Some(menu) = self.pause_menu else {
            return;
        };
        let rows = self.pause_rows(menu.page);
        // a row that went away, an undo whose time ran out, leaves the cursor on the first
        let row = match rows.contains(&menu.row) {
            true => menu.row,
            false => rows.first().copied().unwrap_or(PauseRow::Resume),
        };
        match action {
            Action::GbaDown(Btn::Up | Btn::Down) if menu.page == PausePage::HintAnswer => {
                let lines = self.answer_lines().len();
                self.scroll_hint(action, lines);
            }
            Action::GbaDown(Btn::Up) if !rows.is_empty() => {
                self.pause_at(menu.page, step(&rows, row, false));
            }
            Action::GbaDown(Btn::Down) if !rows.is_empty() => {
                self.pause_at(menu.page, step(&rows, row, true));
            }
            Action::GbaDown(Btn::Left) => self.change_pause_row(row, false),
            Action::GbaDown(Btn::Right) => self.change_pause_row(row, true),
            Action::GbaDown(Btn::A) => self.choose_pause_row(menu.page, row),
            // Y on Wi-Fi or Bluetooth: their list, looked for afresh
            Action::GbaDown(Btn::Y) if row == PauseRow::Wifi && self.wifi.enabled() => {
                self.wifi.scan();
                let first = self.pause_rows(PausePage::Networks).first().copied();
                self.pause_at(PausePage::Networks, first.unwrap_or(row));
            }
            Action::GbaDown(Btn::Y) if row == PauseRow::Bluetooth && self.bluetooth.enabled() => {
                let now = self.now();
                self.bluetooth.look(now);
                let first = self.pause_rows(PausePage::Devices).first().copied();
                self.pause_at(PausePage::Devices, first.unwrap_or(row));
            }
            Action::GbaDown(Btn::X) if menu.page == PausePage::Devices => {
                let now = self.now();
                self.bluetooth.look(now);
            }
            Action::GbaDown(Btn::X) if menu.page == PausePage::Networks => self.wifi.scan(),
            Action::GbaDown(Btn::B) => match menu.page.parent() {
                Some((page, row)) => self.pause_at(page, row),
                None => self.close_pause_menu(),
            },
            Action::QuickMenu => self.close_pause_menu(),
            // a second tap of MENU straight after the one that opened the menu: the switcher
            Action::Polaroids => {
                self.close_pause_menu();
                self.open_polaroids();
            }
            // MENU held down past its tap ejects, menu or not
            Action::Eject => {
                self.close_pause_menu();
                self.eject();
            }
            _ => {}
        }
    }

    fn pause_at(&mut self, page: PausePage, row: PauseRow) {
        if let Some(menu) = &mut self.pause_menu {
            menu.page = page;
            menu.row = row;
        }
    }

    fn change_pause_row(&mut self, row: PauseRow, right: bool) {
        match row {
            PauseRow::ScreenFilter => self.step_filter(right),
            PauseRow::ColourCorrection => self.toggle_colour_correction(),
            PauseRow::FastForward => self.step_ff_speed(right),
            PauseRow::Picture | PauseRow::DsPicture => self.step_picture(right),
            PauseRow::Stick | PauseRow::Cursor => self.step_stick(right),
            PauseRow::DsFulldex => self.toggle_ds_fulldex(),
            PauseRow::DsScreens => self.step_ds_layout(right),
            PauseRow::SwapScreens => self.swap_ds_screens(),
            PauseRow::Hp(row) => self.change_headphones(row, right),
            PauseRow::Wifi => self.toggle_wifi(),
            PauseRow::Bluetooth => self.toggle_bluetooth(),
            PauseRow::HintPhone | PauseRow::HintAi => self.change_hint_row(row, right),
            PauseRow::Brightness => self.step_light(false, right),
            PauseRow::BlueLight => self.step_light(true, right),
            _ => {
                let option = match row {
                    PauseRow::Palette => OptionRow::Palette,
                    PauseRow::Blending => OptionRow::Blending,
                    PauseRow::FastForwardSound => OptionRow::FastForwardSound,
                    PauseRow::Rewind => OptionRow::Rewind,
                    PauseRow::Turbo => OptionRow::Turbo,
                    PauseRow::RunAhead => OptionRow::RunAhead,
                    PauseRow::Borders => OptionRow::Borders,
                    PauseRow::Rumble => OptionRow::Rumble,
                    PauseRow::LoadOnInsert => OptionRow::LoadOnInsert,
                    PauseRow::SaveOnEject => OptionRow::SaveOnEject,
                    PauseRow::Cheevos => OptionRow::Cheevos,
                    PauseRow::Hardcore => OptionRow::Hardcore,
                    _ => return,
                };
                self.change_option(option, right);
            }
        }
    }

    fn choose_pause_row(&mut self, page: PausePage, row: PauseRow) {
        if page == PausePage::Hint {
            if let Some(child) = self.choose_hint_row(row) {
                self.pause_at(child, row);
            }
            return;
        }
        if let Some(child) = row.child() {
            match child {
                PausePage::List => self.read_achievements(),
                PausePage::Hint => self.read_hint(),
                _ => {}
            }
            let first = self.pause_rows(child).first().copied();
            return self.pause_at(child, first.unwrap_or(row));
        }
        match row {
            PauseRow::Resume => self.close_pause_menu(),
            PauseRow::UndoSave | PauseRow::UndoLoad => {
                self.close_pause_menu();
                self.undo();
            }
            PauseRow::States => {
                self.close_pause_menu();
                self.open_polaroids();
            }
            PauseRow::ExitGame => {
                self.close_pause_menu();
                self.eject();
            }
            PauseRow::Restart => {
                self.close_pause_menu();
                self.restart_game();
            }
            PauseRow::Network(i) => self.join_listed_network(usize::from(i)),
            PauseRow::Device(i) => self.use_listed_device(usize::from(i)),
            _ if page != PausePage::Main => self.change_pause_row(row, true),
            _ => {}
        }
    }

    pub fn set_pause_panel(&mut self, panel: Lone) {
        self.pause_panel = Some(panel);
    }

    /// Starts the game in play over from power on, as the console's reset button does; its
    /// save memory stays as it is, and a save or load can no longer be undone.
    pub(crate) fn restart_game(&mut self) {
        let Some(snapshot) = &self.snapshot else {
            return self.refuse();
        };
        snapshot.reset();
        self.pending_undo = None;
        self.hud.toast(Toast::Restarted, self.now());
    }

    /// The save or load that can still be undone, for the game in play.
    fn undo_offer(&self) -> Option<&PendingUndo> {
        let (undo, at) = self.pending_undo.as_ref()?;
        let stem = match undo {
            PendingUndo::Save { stem, .. } | PendingUndo::Load { stem, .. } => stem,
        };
        (self.now().saturating_sub(*at) <= UNDO_GRACE_MS && self.seated() == Some(stem))
            .then_some(undo)
    }

    /// Notes a state just saved as `stamp`, with the oldest it pushed out, for Undo Save.
    pub(crate) fn note_saved(
        &mut self,
        stamp: String,
        evicted: Option<(String, Vec<u8>, Vec<u8>)>,
    ) {
        let Some(stem) = self.seated().map(str::to_string) else {
            return;
        };
        let now = self.now();
        self.pending_undo = Some((
            PendingUndo::Save {
                stem,
                stamp,
                evicted,
            },
            now,
        ));
    }

    /// Notes the game as it was before a load, for Undo Load.
    pub(crate) fn note_loaded(&mut self, prior: Vec<u8>) {
        let Some(stem) = self.seated().map(str::to_string) else {
            return;
        };
        let now = self.now();
        self.pending_undo = Some((PendingUndo::Load { stem, prior }, now));
    }

    /// The oldest state, which a save into a full ring pushes out, kept to be put back.
    pub(crate) fn oldest_if_full(&self) -> Option<(String, Vec<u8>, Vec<u8>)> {
        let ring = self.ring()?;
        let entries = ring.list().ok()?;
        if entries.len() < RING_MAX {
            return None;
        }
        let oldest = entries.last()?;
        let (state, thumb) = ring.read(&oldest.stamp).ok()?;
        Some((oldest.stamp.clone(), state, thumb))
    }

    /// Takes back the save or load made last, as Slot's Undo Save and Undo Load do.
    pub(crate) fn undo(&mut self) {
        let Some(undo) = self.undo_offer().cloned() else {
            return self.refuse();
        };
        self.pending_undo = None;
        match undo {
            PendingUndo::Save { stamp, evicted, .. } => {
                let Some(ring) = self.ring() else {
                    return;
                };
                if let Err(e) = ring.remove(&stamp) {
                    crate::log!("undo save: {e}");
                    return self.refuse();
                }
                if let Some((old, state, thumb)) = evicted {
                    if let Err(e) = ring.push(&state, &thumb, &old) {
                        crate::log!("undo save: could not put {old} back: {e}");
                    }
                }
                self.hud.toast(Toast::SaveUndone, self.now());
            }
            PendingUndo::Load { prior, .. } => {
                if !self.may_load_state() {
                    return self.refuse();
                }
                if let Some(snapshot) = &self.snapshot {
                    snapshot.load(prior);
                }
                self.hud.toast(Toast::LoadUndone, self.now());
            }
        }
    }

    /// The menu over the game: the game dimmed, but on DISPLAY, whose changes show on it; the
    /// bar across the top with the clock and the battery; and the page's panel, in the middle,
    /// or at the bottom on DISPLAY, out of the game's way.
    pub(crate) fn draw_pause_menu(&self, out: &mut Vec<Draw>) {
        let Some(menu) = self.pause_menu_shown() else {
            return;
        };
        let screen = menu.page == PausePage::Screen;
        if !screen {
            out.push(Draw::Rect {
                x: 0.0,
                y: 0.0,
                w: out_w() as f32,
                h: out_h() as f32,
                colour: [0.0, 0.0, 0.0, DIM],
            });
            self.draw_top_bar(out);
        }
        let panel = match menu.page {
            PausePage::Controls => self.controls_panel.as_ref(),
            _ => self.pause_panel.as_ref(),
        };
        let Some(panel) = panel else {
            return;
        };
        match screen {
            false => panel.draw(out),
            true => {
                let [pw, ph] = page();
                let x = pw.saturating_sub(panel.w) / 2;
                let y = ph.saturating_sub(panel.h + 2);
                out.push(quad(
                    panel.tex,
                    panel.w,
                    panel.h,
                    screen_px(x),
                    screen_px(y),
                ));
            }
        }
    }
}

fn on_off(on: bool) -> String {
    if on { "ON" } else { "OFF" }.to_string()
}

impl App {
    /// The name a network or a device row of the game's menu goes by.
    fn listed_name(&self, row: PauseRow) -> Option<String> {
        match row {
            PauseRow::Network(i) => self
                .wifi
                .entries()
                .get(usize::from(i))
                .map(|e| String::from_utf8_lossy(&e.ssid).into_owned()),
            PauseRow::Device(i) => self
                .bluetooth
                .entries()
                .get(usize::from(i))
                .map(|e| e.name.clone()),
            _ => None,
        }
    }

    /// A on a network of WI-FI's list: joins a saved one or an open one. One that wants a
    /// password typed is joined from Settings, which has the keyboard.
    fn join_listed_network(&mut self, i: usize) {
        use crate::wifi_screen::EntryState;
        let Some(e) = self.wifi.entries().get(i).cloned() else {
            return;
        };
        let now = self.now();
        match (e.state, e.saved) {
            (EntryState::Joined | EntryState::Joining, _) => {}
            (_, Some(id)) => self.wifi.select(id, e.ssid, now),
            _ if !e.secured => self.wifi.join(e.ssid, String::new(), None, now),
            _ => self.refuse(),
        }
    }

    /// A on a device of BLUETOOTH's list: pairs a found one, connects a paired one,
    /// disconnects a connected one.
    fn use_listed_device(&mut self, i: usize) {
        use crate::bluetooth_screen::DeviceState;
        let Some(e) = self.bluetooth.entries().get(i).cloned() else {
            return;
        };
        let now = self.now();
        match e.state {
            DeviceState::Found => self.bluetooth.pair(&e.mac, now),
            DeviceState::Paired => self.bluetooth.connect(&e.mac, now),
            DeviceState::Connected => self.bluetooth.disconnect(&e.mac, now),
            DeviceState::Pairing | DeviceState::Connecting => {}
        }
    }
}
