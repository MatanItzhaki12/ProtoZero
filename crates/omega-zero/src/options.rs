//! The GAMEPLAY and SHELF panels Settings opens from CONFIGS: Slot's settings omega-zero did not
//! have, in a lone panel each, as THEME is. Left and Right change the row the cursor is on, A
//! steps it on, and B or MENU go back to Settings. Each row's note, under the rows, says what it
//! does.
//!
//! GAMEPLAY: Fast Forward's speed, its Sound and Rumble, which stood in CONFIGS, then Load State
//! on Insert, Save State on Eject, Rewind, Turbo Buttons, Frame Blending and the Game Boy's
//! Palette. Game Hints opens GAME HINTS (hint_settings.rs): the AI service the in-game menu's
//! Game Hint asks, its key and model. Its last row, Emulators, opens
//! EMULATORS: the core each system's games run on unless one was switched by hand in the core
//! picker, and a row a system to put those back on it.
//!
//! SHELF: Recents, Game Titles, the Clock's 12 or 24 hours, Lid Power Off, the Boot Animation,
//! the opening's terminal, off unless switched on, and the Menu Sounds and Menu Music.
//!
//! ACHIEVEMENTS, opened from CONFIGS' RetroAchievements: switching them on, the account and
//! Hardcore. Its Account row signs in on the keyboard, as Labels signs in to ScreenScraper: A
//! asks for the user name and then the password, and Y signs out.

use omega_input::{Action, Btn};
use omega_store::{Blending, Core, Platform, LID_OFF_MINUTES, MENU_VOLUME_MAX};
use omega_ui::kit::palette::Palette;
use omega_ui::kit::panel::panel_face;
use omega_ui::kit::row::{panel_height, row_face, row_rect, Row};
use omega_ui::{Draw, Keyboard, QuickValue, Toast, UndoFace};

use crate::app::{App, Phase};
use crate::nav::Dir;
use crate::screens::keyboard::{type_key, Typed};
use crate::screens::lone::{notes, notes_height, over, rows_height, Lone, NOTE_GAP, NOTE_X};
use crate::screens::settings::{ff_next, SettingsRow};

mod cores;
mod panel;
mod screen;
mod typing;
mod values;

pub use panel::{options_panel_face, options_panel_face_w};

/// How wide a panel is, in art pixels: room for Load State on Insert and a palette's name.
pub const PANEL_W: u32 = 268;

/// How many rows a panel shows at once, GAMEPLAY's all: a longer list, as a NAS's folders can
/// be, shows those round the lit one.
pub const VIEW_ROWS: usize = 13;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum OptionsPage {
    /// How games are drawn, and the screen's brightness and blue light.
    Display,
    Gameplay,
    Shelf,
    /// RetroAchievements, opened from CONFIGS.
    Achievements,
    /// Each system's default core, opened from GAMEPLAY's last row.
    Emulators,
    /// The name and the relay of online play, opened from GAMEPLAY.
    Online,
    /// Saves, opened from CONFIGS: NAS Backup, Search Games, and each system with games that
    /// have anything on the card.
    Saves,
    /// A system's games with anything on the card, or those a search found.
    SavesGames,
    /// A game: its Save and its Save States.
    GameSaves,
    /// A game's save, Back Up Now, its backups and Delete Save.
    SaveMenu,
    /// A game's save states, the resume point among them.
    StatesMenu,
    /// Save Backup, opened from SAVES' NAS Backup: saves copied to a NAS.
    Backup,
    /// The NASes on this Wi-Fi, opened from SAVE BACKUP's NAS.
    Nas,
    /// The NAS's shares and folders, opened from SAVE BACKUP's Folder.
    Folder,
    /// The saves on the NAS that differ from the handheld's, opened from Sync From Backup.
    Restore,
    /// The headphones connected, opened from Bluetooth with START on them.
    Headphones,
    /// The menu sounds and the shelf's tune, and how loud each is, opened from SHELF.
    Sound,
    /// How DS games show their two screens and touch the touch screen, opened from GAMEPLAY.
    Ds,
    /// Friends on or off, the handheld's name and friend code, and what friends see of it,
    /// opened from CONFIGS.
    Friends,
    /// The AI service Game Hint asks, its key and model (hint_settings.rs), opened from
    /// GAMEPLAY.
    Hints,
    /// The QR code for the page a phone pastes the API key on (hint_key_page.rs), opened from
    /// GAME HINTS' API Key on the Wi-Fi.
    HintKey,
    /// First boot's (setup.rs): waiting for the network's time, signing in to
    /// RetroAchievements or not, and the handheld's name.
    SetupTime,
    SetupCheevos,
    SetupName,
    /// The setup's HOW TO CONTINUE, on first boot once online or from Settings' Set Up: on a
    /// phone or a computer, on the handheld, or neither.
    SetupHow,
    /// On a Phone or Computer: the QR code and address of the setup's page, what it has sent,
    /// and Done (setup_phone.rs).
    SetupPhone,
    /// On This Handheld's second step, after RetroAchievements: ScreenScraper's sign-in.
    SetupScraper,
}

/// The systems with more than one core to run on, so a default to pick.
pub const EMULATOR_SYSTEMS: [Platform; 2] = [Platform::Gba, Platform::Snes];

impl OptionsPage {
    /// One of Settings › Saves' own panels, whose rows A acts on in `saves_settings`.
    pub fn is_saves(self) -> bool {
        matches!(
            self,
            OptionsPage::Saves
                | OptionsPage::SavesGames
                | OptionsPage::GameSaves
                | OptionsPage::SaveMenu
                | OptionsPage::StatesMenu
        )
    }

    /// One of first boot's steps, which B never leaves.
    pub fn is_setup(self) -> bool {
        matches!(
            self,
            OptionsPage::SetupTime
                | OptionsPage::SetupCheevos
                | OptionsPage::SetupName
                | OptionsPage::SetupHow
                | OptionsPage::SetupPhone
                | OptionsPage::SetupScraper
        )
    }

    pub fn title(self) -> &'static str {
        match self {
            OptionsPage::Display => "DISPLAY",
            OptionsPage::Gameplay => "GAMEPLAY",
            OptionsPage::Shelf => "SHELF",
            OptionsPage::Achievements => "ACHIEVEMENTS",
            OptionsPage::Emulators => "EMULATORS",
            OptionsPage::Online => "ONLINE PLAY",
            OptionsPage::Saves => "SAVES",
            OptionsPage::SavesGames => "GAMES",
            OptionsPage::GameSaves => "GAME",
            OptionsPage::SaveMenu => "SAVE",
            OptionsPage::StatesMenu => "STATES",
            OptionsPage::Backup => "SAVE BACKUP",
            OptionsPage::Nas => "FIND NAS",
            OptionsPage::Folder => "FOLDER",
            OptionsPage::Restore => "FROM BACKUP",
            OptionsPage::Headphones => "HEADPHONES",
            OptionsPage::Sound => "SOUND",
            OptionsPage::Ds => "NINTENDO DS",
            OptionsPage::Friends => "FRIENDS",
            OptionsPage::Hints => "GAME HINTS",
            OptionsPage::HintKey => "PASTE KEY",
            OptionsPage::SetupTime => "DATE & TIME",
            OptionsPage::SetupCheevos => "RETROACHIEVEMENTS",
            OptionsPage::SetupName => "YOUR NAME",
            OptionsPage::SetupHow => "HOW TO CONTINUE",
            OptionsPage::SetupPhone => "PHONE OR COMPUTER",
            OptionsPage::SetupScraper => "SCREENSCRAPER",
        }
    }

    pub fn rows(self) -> &'static [OptionRow] {
        match self {
            // as the game's menu has them, in the same order
            OptionsPage::Display => &[
                OptionRow::ScreenFilter,
                OptionRow::Palette,
                OptionRow::ColourCorrection,
                OptionRow::Blending,
                OptionRow::Brightness,
                OptionRow::BlueLight,
                OptionRow::Borders,
                OptionRow::PspScreen,
            ],
            OptionsPage::Gameplay => &[
                OptionRow::FastForward,
                OptionRow::FastForwardSound,
                OptionRow::Rewind,
                OptionRow::Turbo,
                OptionRow::RunAhead,
                OptionRow::Rumble,
                OptionRow::LoadOnInsert,
                OptionRow::SaveOnEject,
                OptionRow::OnlinePlay,
                OptionRow::NintendoDs,
                OptionRow::GameHints,
                OptionRow::Emulators,
            ],
            OptionsPage::Online => &[OptionRow::OnlineName, OptionRow::Relay],
            OptionsPage::Friends => &[
                OptionRow::FriendsOn,
                OptionRow::FriendsOpen,
                OptionRow::OnlineName,
                OptionRow::FriendCode,
                OptionRow::FriendsOnline,
                OptionRow::FriendsGame,
                OptionRow::FriendToasts,
            ],
            OptionsPage::Hints => &[
                OptionRow::HintAi,
                OptionRow::HintKey,
                OptionRow::HintModel,
                OptionRow::HintFree,
            ],
            // only its QR code, drawn under the title
            OptionsPage::HintKey => &[],
            OptionsPage::SetupTime => &[OptionRow::SetupTime],
            OptionsPage::SetupCheevos => &[OptionRow::SetupSignIn, OptionRow::SetupSkip],
            OptionsPage::SetupName => &[OptionRow::OnlineName, OptionRow::SetupDone],
            OptionsPage::SetupHow => &[
                OptionRow::SetupPhone,
                OptionRow::SetupHandheld,
                OptionRow::SetupSkip,
            ],
            // under the QR code: what the page has sent, and Done
            OptionsPage::SetupPhone => &[
                OptionRow::SetupArrived,
                OptionRow::SetupSending,
                OptionRow::SetupWebDone,
            ],
            OptionsPage::SetupScraper => &[OptionRow::SetupScraperSignIn, OptionRow::SetupSkip],
            OptionsPage::Ds => &[
                OptionRow::DsFulldex,
                OptionRow::DsLayout,
                OptionRow::DsScreen,
                OptionRow::DsCursor,
            ],
            OptionsPage::Backup => &[
                OptionRow::BackupOn,
                OptionRow::BackupNas,
                OptionRow::BackupUser,
                OptionRow::BackupPassword,
                OptionRow::BackupFolder,
                OptionRow::BackupNow,
                OptionRow::BackupRestore,
            ],
            // what the card has: `App::page_rows`
            OptionsPage::Saves => &[OptionRow::SavesNas],
            OptionsPage::SavesGames => &[OptionRow::SavesNoMatch],
            OptionsPage::GameSaves => &[OptionRow::GameSaveMenu],
            OptionsPage::SaveMenu => &[OptionRow::GameSave],
            OptionsPage::StatesMenu => &[OptionRow::GameNoStates],
            // what the NAS has: `App::page_rows`
            OptionsPage::Nas => &[OptionRow::NasAddress],
            OptionsPage::Folder => &[OptionRow::FolderUse],
            OptionsPage::Restore => &[OptionRow::RestoreItem(0)],
            // what the headphones have: `App::page_rows`
            OptionsPage::Headphones => &[],
            OptionsPage::Achievements => {
                &[OptionRow::Cheevos, OptionRow::Account, OptionRow::Hardcore]
            }
            OptionsPage::Emulators => &[
                OptionRow::DefaultCore(Platform::Gba),
                OptionRow::Switched(Platform::Gba),
                OptionRow::DefaultCore(Platform::Snes),
                OptionRow::Switched(Platform::Snes),
            ],
            OptionsPage::Shelf => &[
                OptionRow::Recents,
                OptionRow::ShelfSort,
                OptionRow::Titles,
                OptionRow::Clock,
                OptionRow::LidOff,
                OptionRow::BootAnimation,
                OptionRow::Sound,
                OptionRow::Theme,
                OptionRow::Labels,
            ],
            OptionsPage::Sound => &[
                OptionRow::MenuSounds,
                OptionRow::SoundsVolume,
                OptionRow::MenuMusic,
                OptionRow::MusicVolume,
            ],
        }
    }

    /// The Settings row that opens it, or the panel it opens from.
    pub fn settings_row(self) -> SettingsRow {
        match self {
            OptionsPage::Display => SettingsRow::Display,
            OptionsPage::Gameplay
            | OptionsPage::Emulators
            | OptionsPage::Online
            | OptionsPage::Ds
            | OptionsPage::Hints
            | OptionsPage::HintKey => SettingsRow::Gameplay,
            OptionsPage::Shelf | OptionsPage::Sound => SettingsRow::Shelf,
            OptionsPage::Achievements => SettingsRow::Achievements,
            OptionsPage::Friends => SettingsRow::Friends,
            OptionsPage::SetupTime | OptionsPage::SetupName => SettingsRow::DateTime,
            OptionsPage::SetupCheevos => SettingsRow::Achievements,
            OptionsPage::SetupHow | OptionsPage::SetupPhone | OptionsPage::SetupScraper => {
                SettingsRow::SetUp
            }
            OptionsPage::Saves
            | OptionsPage::SavesGames
            | OptionsPage::GameSaves
            | OptionsPage::SaveMenu
            | OptionsPage::StatesMenu
            | OptionsPage::Backup
            | OptionsPage::Nas
            | OptionsPage::Folder
            | OptionsPage::Restore => SettingsRow::Backup,
            OptionsPage::Headphones => SettingsRow::Bluetooth,
        }
    }

    /// The panel and row B goes back to, for a panel opened from another; none for one
    /// Settings opens.
    pub fn parent(self) -> Option<(OptionsPage, OptionRow)> {
        match self {
            OptionsPage::Emulators => Some((OptionsPage::Gameplay, OptionRow::Emulators)),
            OptionsPage::Sound => Some((OptionsPage::Shelf, OptionRow::Sound)),
            OptionsPage::Online => Some((OptionsPage::Gameplay, OptionRow::OnlinePlay)),
            OptionsPage::Ds => Some((OptionsPage::Gameplay, OptionRow::NintendoDs)),
            OptionsPage::Hints => Some((OptionsPage::Gameplay, OptionRow::GameHints)),
            OptionsPage::HintKey => Some((OptionsPage::Hints, OptionRow::HintKey)),
            OptionsPage::SavesGames => Some((OptionsPage::Saves, OptionRow::SavesSearch)),
            OptionsPage::GameSaves => Some((OptionsPage::SavesGames, OptionRow::SavesGame(0))),
            OptionsPage::SaveMenu => Some((OptionsPage::GameSaves, OptionRow::GameSaveMenu)),
            OptionsPage::StatesMenu => Some((OptionsPage::GameSaves, OptionRow::GameStatesMenu)),
            OptionsPage::Backup => Some((OptionsPage::Saves, OptionRow::SavesNas)),
            OptionsPage::Nas => Some((OptionsPage::Backup, OptionRow::BackupNas)),
            OptionsPage::Folder => Some((OptionsPage::Backup, OptionRow::BackupFolder)),
            OptionsPage::Restore => Some((OptionsPage::Backup, OptionRow::BackupRestore)),
            OptionsPage::Display
            | OptionsPage::Gameplay
            | OptionsPage::Shelf
            | OptionsPage::Achievements
            | OptionsPage::Friends
            | OptionsPage::SetupTime
            | OptionsPage::SetupCheevos
            | OptionsPage::SetupName
            | OptionsPage::SetupHow
            | OptionsPage::SetupPhone
            | OptionsPage::SetupScraper
            | OptionsPage::Saves
            | OptionsPage::Headphones => None,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum OptionRow {
    /// DISPLAY: the screen filter, colour correction, and the screen's brightness and blue light
    /// filter, as the game's menu has them.
    ScreenFilter,
    ColourCorrection,
    Brightness,
    BlueLight,
    /// omega-zero's border round a picture that leaves the screen bare, on or off.
    Borders,
    /// Fast Forward's speed, which stood in CONFIGS.
    FastForward,
    FastForwardSound,
    Rumble,
    LoadOnInsert,
    SaveOnEject,
    Rewind,
    Turbo,
    RunAhead,
    Blending,
    Palette,
    Recents,
    Titles,
    Clock,
    LidOff,
    BootAnimation,
    /// SHELF: the games by name or by how long each was played.
    ShelfSort,
    /// SAVES: the same, for the games under each system.
    SavesSort,
    /// SHELF's way into the SOUND panel.
    Sound,
    /// SHELF: the THEME and LABELS screens, which stood in Settings.
    Theme,
    Labels,
    MenuSounds,
    SoundsVolume,
    MenuMusic,
    MusicVolume,
    /// GAMEPLAY's way into the EMULATORS panel.
    Emulators,
    /// The core a system's games run on unless switched by hand.
    DefaultCore(Platform),
    /// How many of a system's games were switched to another core by hand: A puts them back.
    Switched(Platform),
    Cheevos,
    /// The RetroAchievements account: A signs in on the keyboard, Y signs out.
    Account,
    Hardcore,
    /// GAMEPLAY's way into the ONLINE PLAY panel.
    OnlinePlay,
    /// The name online rooms show: A types it on the keyboard.
    OnlineName,
    /// The relay an online room is opened through.
    Relay,
    /// How a PSP game is shown unless set for itself: Fit, Actual or Stretch.
    PspScreen,
    /// How a DS game's picture is shown: Integer, Fit or Stretch, for a game not set itself.
    DsScreen,
    /// GAMEPLAY's way into the NINTENDO DS panel.
    NintendoDs,
    /// GAMEPLAY's way into the GAME HINTS panel.
    GameHints,
    /// Whether Fulldex lays a DS game's two screens out as one unless switched for itself.
    DsFulldex,
    /// How a DS game's two screens show unless set for itself, where Fulldex does not.
    DsLayout,
    /// How L2 brings up a DS game's touch cursor unless set for itself: held or pressed.
    DsCursor,
    /// SAVES' way into SAVE BACKUP, the keyboard for a search, Auto Backup, Back Up All Saves,
    /// a system's games, and the room on the card.
    SavesNas,
    SavesSearch,
    SavesAutoBackup,
    SavesBackUpAll,
    SavesSystem(Platform),
    SavesCardSpace,
    /// A row of the cart editor's panel.
    CartEdit(crate::cart_editor::EditRow),
    /// A game in GAMES, by its place in the list: A opens GAME. And the row of a list with none.
    SavesGame(u16),
    SavesNoMatch,
    /// GAME's ways into SAVE and STATES.
    GameSaveMenu,
    GameStatesMenu,
    /// SAVE: the save and Back Up Now, then under the Backups heading each backup kept by its
    /// place. X deletes the save or a backup, and Y restores a backup.
    GameSave,
    GameBackUp,
    GameBackupsHeading,
    GameBackup(u16),
    /// STATES: a state by its place, and the row of a game with none. X deletes a state, and Y
    /// makes it the one the game resumes from.
    GameState(u16),
    GameNoStates,
    /// Save Backup, on or off.
    BackupOn,
    /// The NAS: A opens FIND NAS.
    BackupNas,
    /// Who signs in to the NAS, and their password: A types each.
    BackupUser,
    BackupPassword,
    /// The folder saves go to: A opens FOLDER.
    BackupFolder,
    /// Where the copying stands: A copies now.
    BackupNow,
    /// The saves on the NAS that differ from the handheld's: A opens FROM BACKUP.
    BackupRestore,
    /// A save on the NAS that differs from the handheld's, by its place in the list.
    RestoreItem(u16),
    /// A NAS found on the network, by its place in the list.
    NasFound(u8),
    /// A NAS's address, typed on the keyboard.
    NasAddress,
    /// FOLDER: the folder open picked, a folder made in it, and a share or folder in it.
    FolderUse,
    FolderNew,
    FolderItem(u16),
    /// A row of HEADPHONES.
    Hp(crate::headphones_menu::HpRow),
    /// FRIENDS in Settings: friends on or off, the handheld's friend code, whether friends see
    /// it online and the game it plays, and the toasts of theirs.
    FriendsOn,
    /// What opens the friends list from anywhere, START and MENU: A opens it now.
    FriendsOpen,
    FriendCode,
    FriendsOnline,
    FriendsGame,
    FriendToasts,
    /// The friends list: Add Friend, a request to answer, a friend by their place among those
    /// shown, and one asked who has not answered yet.
    FriendAdd,
    FriendRequest(u16),
    Friend(u16),
    FriendAsked(u16),
    /// A friend's own panel: join their room, invite them to yours, put in their game, and
    /// remove them.
    FriendJoin,
    FriendInvite,
    FriendPlay,
    FriendRemove,
    /// First boot's: the network's time waited for, Sign In and Skip on RETROACHIEVEMENTS,
    /// and Continue under the name.
    SetupTime,
    SetupSignIn,
    SetupSkip,
    SetupDone,
    /// HOW TO CONTINUE's ways: the setup's page on a phone or a computer, or the handheld's own
    /// steps.
    SetupPhone,
    SetupHandheld,
    /// PHONE OR COMPUTER's: how many files have arrived, the one on its way, and Done.
    SetupArrived,
    SetupSending,
    SetupWebDone,
    /// SCREENSCRAPER's Sign In.
    SetupScraperSignIn,
    /// GAME HINTS: the AI service Ask AI sends to, its key and model, Gemini's free tier, and
    /// the chat app Ask on Phone opens.
    HintAi,
    HintKey,
    HintModel,
    HintFree,
}

impl OptionRow {
    /// A heading over the rows under it, drawn dim and passed over by the cursor.
    pub fn heading(self) -> bool {
        matches!(self, OptionRow::GameBackupsHeading)
    }

    /// A row that only says how something stands, drawn as any row but passed over by the
    /// cursor.
    pub fn shown_only(self) -> bool {
        matches!(self, OptionRow::SetupArrived | OptionRow::SetupSending)
    }

    /// A opens the keyboard or a panel on the row rather than stepping it: the row ends in a ›.
    pub fn opens(self) -> bool {
        matches!(
            self,
            OptionRow::Account
                | OptionRow::Emulators
                | OptionRow::Sound
                | OptionRow::Theme
                | OptionRow::Labels
                | OptionRow::OnlinePlay
                | OptionRow::NintendoDs
                | OptionRow::GameHints
                | OptionRow::OnlineName
                | OptionRow::BackupNas
                | OptionRow::BackupUser
                | OptionRow::BackupPassword
                | OptionRow::BackupFolder
                | OptionRow::BackupRestore
                | OptionRow::SavesNas
                | OptionRow::SavesSearch
                | OptionRow::SavesSystem(_)
                | OptionRow::SavesGame(_)
                | OptionRow::GameSaveMenu
                | OptionRow::GameStatesMenu
                | OptionRow::NasAddress
                | OptionRow::FolderNew
                | OptionRow::FolderItem(_)
                | OptionRow::FriendAdd
                | OptionRow::Friend(_)
                | OptionRow::FriendsOpen
                | OptionRow::SetupSignIn
                | OptionRow::SetupPhone
                | OptionRow::SetupHandheld
                | OptionRow::SetupScraperSignIn
                | OptionRow::HintKey
                | OptionRow::HintModel
        )
    }

    /// Left and Right step the row's value, which stands between a ◀ and a ▶ while it is lit.
    pub fn carets(self) -> bool {
        if let OptionRow::CartEdit(row) = self {
            return crate::cart_editor::row_carets(row);
        }
        !self.opens()
            && !matches!(
                self,
                OptionRow::Switched(_)
                    | OptionRow::BackupNow
                    | OptionRow::NasFound(_)
                    | OptionRow::FolderUse
                    | OptionRow::RestoreItem(_)
                    | OptionRow::SavesNoMatch
                    | OptionRow::SavesBackUpAll
                    | OptionRow::SavesCardSpace
                    | OptionRow::GameSave
                    | OptionRow::GameBackUp
                    | OptionRow::GameBackup(_)
                    | OptionRow::GameState(_)
                    | OptionRow::GameNoStates
                    | OptionRow::GameBackupsHeading
                    | OptionRow::FriendCode
                    | OptionRow::FriendRequest(_)
                    | OptionRow::FriendAsked(_)
                    | OptionRow::FriendJoin
                    | OptionRow::FriendInvite
                    | OptionRow::FriendPlay
                    | OptionRow::FriendRemove
                    | OptionRow::SetupTime
                    | OptionRow::SetupSkip
                    | OptionRow::SetupDone
                    | OptionRow::SetupArrived
                    | OptionRow::SetupSending
                    | OptionRow::SetupWebDone
                    | OptionRow::HintFree
            )
            && !matches!(self, OptionRow::Hp(row) if !row.steps())
    }

    pub fn label(self) -> &'static str {
        match self {
            OptionRow::ScreenFilter => "Screen Filter",
            OptionRow::ColourCorrection => "Color Correction",
            OptionRow::Brightness => "Brightness",
            OptionRow::BlueLight => "Blue Light Filter",
            OptionRow::Borders => "Borders",
            OptionRow::FastForward => "Fast Forward",
            OptionRow::FastForwardSound => "Fast Forward Sound",
            OptionRow::Rumble => "Rumble",
            OptionRow::LoadOnInsert => "Load State on Insert",
            OptionRow::SaveOnEject => "Save State on Eject",
            OptionRow::Rewind => "Rewind",
            OptionRow::Turbo => "Turbo Buttons",
            OptionRow::RunAhead => "Run-Ahead",
            OptionRow::Blending => "Frame Blending",
            OptionRow::Palette => "Game Boy Palette",
            OptionRow::Recents => "Recents",
            OptionRow::ShelfSort | OptionRow::SavesSort => "Sort Games",
            OptionRow::Titles => "Game Titles",
            OptionRow::Clock => "Clock",
            OptionRow::LidOff => "Lid Power Off",
            OptionRow::BootAnimation => "Boot Animation",
            OptionRow::Sound => "Sound",
            OptionRow::Theme => "Theme",
            OptionRow::Labels => "Labels",
            OptionRow::MenuSounds => "Menu Sounds",
            OptionRow::SoundsVolume => "Sounds Volume",
            OptionRow::MenuMusic => "Menu Music",
            OptionRow::MusicVolume => "Music Volume",
            OptionRow::Emulators => "Emulators",
            OptionRow::DefaultCore(Platform::Snes) => "SNES Default",
            OptionRow::DefaultCore(_) => "GBA Default",
            OptionRow::Switched(Platform::Snes) => "SNES Switched Games",
            OptionRow::Switched(_) => "GBA Switched Games",
            OptionRow::Cheevos => "Achievements",
            OptionRow::Account => "Account",
            OptionRow::Hardcore => "Hardcore",
            OptionRow::OnlinePlay => "Online Play",
            OptionRow::OnlineName => "Name",
            OptionRow::Relay => "Relay",
            OptionRow::PspScreen => "PSP Screen",
            OptionRow::DsScreen => "Picture",
            OptionRow::NintendoDs => "Nintendo DS",
            OptionRow::GameHints => "Game Hints",
            OptionRow::DsFulldex => "Fulldex",
            OptionRow::DsLayout => "Screens",
            OptionRow::DsCursor => "Touch Cursor",
            OptionRow::SavesNas => "NAS Backup",
            OptionRow::SavesSearch => "Search Games",
            OptionRow::SavesAutoBackup => "Auto Backup",
            OptionRow::SavesBackUpAll => "Back Up All Saves",
            OptionRow::SavesCardSpace => "Card Space",
            // the editor names its rows for the cart's system: `CartEditor::view`
            OptionRow::CartEdit(row) => row.label(omega_store::Platform::Gba),
            OptionRow::SavesNoMatch => "No Games Found",
            OptionRow::GameSaveMenu => "Save",
            OptionRow::GameStatesMenu => "Save States",
            OptionRow::GameSave => "Current Save",
            OptionRow::GameBackUp => "Back Up Now",
            OptionRow::GameNoStates => "No Save States",
            OptionRow::GameBackupsHeading => "Backups",
            // a system's, a game's, a backup's or a state's own: `App::option_label`
            OptionRow::SavesSystem(_)
            | OptionRow::SavesGame(_)
            | OptionRow::GameBackup(_)
            | OptionRow::GameState(_) => "",
            OptionRow::BackupOn => "Save Backup",
            OptionRow::BackupNas => "NAS",
            OptionRow::BackupUser => "User",
            OptionRow::BackupPassword => "Password",
            OptionRow::BackupFolder => "Folder",
            OptionRow::BackupNow => "Back Up Now",
            OptionRow::BackupRestore => "Sync From Backup",
            // a NAS's, a folder's or a game's own name: `App::option_label`
            OptionRow::NasFound(_) | OptionRow::FolderItem(_) | OptionRow::RestoreItem(_) => "",
            OptionRow::NasAddress => "Type Its Address",
            OptionRow::FolderUse => "Use This Folder",
            OptionRow::FolderNew => "New Folder",
            OptionRow::Hp(row) => row.label(),
            OptionRow::FriendsOn => "Friends",
            OptionRow::FriendsOpen => "Friends List",
            OptionRow::FriendCode => "Friend Code",
            OptionRow::FriendsOnline => "Show Online",
            OptionRow::FriendsGame => "Show Game",
            OptionRow::FriendToasts => "Friend Toasts",
            OptionRow::FriendAdd => "Add Friend",
            // a friend's own name: `App::friends_label`
            OptionRow::FriendRequest(_) | OptionRow::Friend(_) | OptionRow::FriendAsked(_) => "",
            OptionRow::FriendJoin => "Join",
            OptionRow::FriendInvite => "Invite",
            OptionRow::FriendPlay => "Launch Their Game",
            OptionRow::FriendRemove => "Remove Friend",
            OptionRow::SetupTime => "Network Time",
            OptionRow::SetupSignIn => "Sign In",
            OptionRow::SetupSkip => "Skip",
            OptionRow::SetupDone => "Continue",
            OptionRow::SetupPhone => "On a Phone or Computer",
            OptionRow::SetupHandheld => "On This Handheld",
            OptionRow::SetupArrived => "Received",
            // the file on its way: `App::setup_label`
            OptionRow::SetupSending => "",
            OptionRow::SetupWebDone => "Done",
            OptionRow::SetupScraperSignIn => "Sign In",
            OptionRow::HintAi => "AI on Handheld",
            OptionRow::HintKey => "API Key",
            OptionRow::HintModel => "Model",
            OptionRow::HintFree => "Free API Key",
        }
    }

    /// What the row does, in the note under the rows while it is lit.
    pub fn note(self) -> &'static str {
        match self {
            OptionRow::ScreenFilter => "LCD, a grid between pixels or none",
            OptionRow::ColourCorrection => "Colors as the old screens had",
            OptionRow::Brightness => "SELECT+Up and Down do this too",
            OptionRow::BlueLight => "Warms the picture for the dark",
            OptionRow::Borders => "A little console round a smaller picture",
            OptionRow::FastForward => "How fast fast-forward plays",
            OptionRow::FastForwardSound => "Sound while fast-forwarding",
            OptionRow::Rumble => "For games with a rumble pak",
            OptionRow::LoadOnInsert => "A picks up where you left off",
            OptionRow::SaveOnEject => "Ejecting saves where you were",
            OptionRow::Rewind => "Hold L2 to go back",
            OptionRow::Turbo => "Hold X and Y for turbo A and B",
            OptionRow::RunAhead => "A frame sooner on gpSP",
            OptionRow::Blending => "Smooths flicker; ghosting is mGBA's",
            OptionRow::Palette => "Original Game Boy games only",
            OptionRow::Recents => "A shelf of your last 10 games",
            OptionRow::ShelfSort => "By name, or the most played first",
            OptionRow::SavesSort => "Each system's games by name or play time",
            OptionRow::Titles => "The cart's name over the shelf",
            OptionRow::Clock => "12 or 24-hour time",
            OptionRow::LidOff => "A shut lid powers off after this",
            OptionRow::BootAnimation => "The terminal before the shelf",
            OptionRow::Sound => "Menu sounds and music",
            OptionRow::Theme => "The background, its color and the font",
            OptionRow::Labels => "Cart labels: ScreenScraper and the holo",
            OptionRow::MenuSounds => "Clicks and chimes in the menus",
            OptionRow::SoundsVolume => "How loud the menu sounds are",
            OptionRow::MenuMusic => "A soft tune on the shelf",
            OptionRow::MusicVolume => "How loud the tune is",
            OptionRow::Emulators => "Each system's default core",
            OptionRow::DefaultCore(_) => "Games not switched by hand",
            OptionRow::Switched(_) => "A puts them on the default",
            OptionRow::Cheevos => "Check games for achievements",
            OptionRow::Account => "A signs in, Y signs out",
            OptionRow::Hardcore => "No state loads or rewind, from the next game",
            OptionRow::OnlinePlay => "Your name and relay for online rooms",
            OptionRow::OnlineName => "What the other player sees",
            OptionRow::Relay => "The nearest is the quickest",
            OptionRow::PspScreen => "Fit fills the width; each game can differ",
            OptionRow::DsScreen => "Integer keeps pixels even; R2 in a game steps it",
            OptionRow::NintendoDs => "The two screens and the touch screen",
            OptionRow::GameHints => "AI keys and the phone chat for Game Hint",
            OptionRow::DsFulldex => "Pokémon's two screens as one; each game can differ",
            OptionRow::DsLayout => "How both show without Fulldex; each game can differ",
            OptionRow::DsCursor => "L2 touches with the D-pad and A; each game can differ",
            OptionRow::SavesNas => "Saves copied to a NAS, and back",
            OptionRow::SavesSearch => "Find a game by its name",
            OptionRow::SavesAutoBackup => "How many automatic backups each game keeps",
            OptionRow::SavesBackUpAll => "Keeps a copy of every save on the handheld",
            OptionRow::SavesCardSpace => "The room left on the card",
            OptionRow::CartEdit(_) => "",
            OptionRow::SavesSystem(_) => "Its games' saves and states",
            OptionRow::SavesGame(_) => "Its save and its states",
            OptionRow::SavesNoMatch => "No games here",
            OptionRow::GameSaveMenu => "Its save and backups",
            OptionRow::GameStatesMenu => "Its save states",
            OptionRow::GameSave => "X deletes it",
            OptionRow::GameBackUp => "Keeps a copy of the save on the handheld",
            OptionRow::GameBackup(_) => "Y restores it, X deletes it",
            OptionRow::GameState(_) => "X deletes it",
            OptionRow::GameNoStates => "Saved states and the resume point show here",
            OptionRow::GameBackupsHeading => "Copies of the save, kept on the handheld",
            OptionRow::BackupOn => "Saves copy to a NAS as they're made",
            OptionRow::BackupNas => "A Samba share on this Wi-Fi",
            OptionRow::BackupUser => "None signs in as a guest",
            OptionRow::BackupPassword => "The user's password",
            OptionRow::BackupFolder => "Where saves go on the NAS",
            OptionRow::BackupNow => "A copies every save now",
            OptionRow::BackupRestore => "Saves on the NAS unlike the handheld's",
            OptionRow::RestoreItem(_) => "A copies it to the handheld",
            OptionRow::Hp(row) => row.note(),
            OptionRow::FriendsOn => "See friends and what they play",
            OptionRow::FriendsOpen => "Press START+MENU anywhere to open it",
            OptionRow::FriendCode => "Friends type this to add you",
            OptionRow::FriendsOnline => "Off, friends see you as offline",
            OptionRow::FriendsGame => "Whether friends see what you play",
            OptionRow::FriendToasts => "A note when a friend comes online or plays",
            OptionRow::FriendAdd => "Type their friend code",
            OptionRow::FriendInvite => "Opens a room and asks them in",
            OptionRow::FriendRemove => "They are taken off your list",
            OptionRow::SetupTime => "Setting the date and time from the network",
            OptionRow::SetupSignIn => "Your account, for achievements and your name",
            OptionRow::SetupSkip => "Settings can sign in later",
            OptionRow::SetupDone => "Friends and online rooms see this name",
            OptionRow::SetupPhone => "Send games and sign in from a bigger screen",
            OptionRow::SetupHandheld => "Sign in here, on the keyboard",
            OptionRow::SetupArrived | OptionRow::SetupSending | OptionRow::SetupWebDone => {
                "Scan the code with a phone's camera"
            }
            OptionRow::SetupScraperSignIn => "Your account, for cart labels",
            OptionRow::HintAi => "Game Hint asks it, with your own API key",
            OptionRow::HintFree => "Gemini's API has a free tier: A picks it",
            // the service's own: `App::hints_note`
            OptionRow::HintKey | OptionRow::HintModel => "",
            // a friend's own: `App::friends_note`
            OptionRow::FriendRequest(_)
            | OptionRow::Friend(_)
            | OptionRow::FriendAsked(_)
            | OptionRow::FriendJoin
            | OptionRow::FriendPlay => "",
            OptionRow::NasFound(_) => "A picks this NAS",
            OptionRow::NasAddress => "Its name or address, as 192.168.1.5",
            OptionRow::FolderUse => "Saves go to the folder open",
            OptionRow::FolderNew => "A names a folder to make here",
            OptionRow::FolderItem(_) => "A opens it, B goes back up",
        }
    }
}

/// What the keyboard asks for while signing in: the user name, then the password.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Step {
    User,
    Password,
    /// The name for online rooms, typed on its own.
    OnlineName,
    /// Saves: what to look for in the games' names.
    SearchGames,
    /// Saves: a backup's name, blank to go by its date and time again.
    RenameBackup,
    /// Save Backup: the NAS's user and password, a NAS's address, and a new folder's name.
    BackupUser,
    BackupPassword,
    NasAddress,
    NewFolder,
    /// Game Hints: the AI service's API key, and the model to ask, blank for its default.
    AiKey,
    AiModel,
    /// The setup's SCREENSCRAPER: the user name, then the password.
    ScraperUser,
    ScraperPassword,
}

impl Step {
    /// Typing nothing is an answer: no user is a guest, no password is none.
    fn may_be_empty(self) -> bool {
        matches!(
            self,
            Step::BackupUser
                | Step::BackupPassword
                | Step::RenameBackup
                | Step::AiKey
                | Step::AiModel
        )
    }
}

/// The keyboard up over the panel, signing in to RetroAchievements.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignIn {
    pub step: Step,
    /// The user name typed, once the password is being asked for.
    pub user: String,
    pub keys: Keyboard,
}

impl SignIn {
    pub fn prompt(&self) -> String {
        match self.step {
            Step::User => "RetroAchievements user name".to_string(),
            Step::OnlineName => "Your name in online rooms".to_string(),
            Step::BackupUser => "The NAS's user, or none for a guest".to_string(),
            Step::BackupPassword => "The NAS user's password".to_string(),
            Step::NasAddress => "The NAS's name or address".to_string(),
            Step::NewFolder => "The new folder's name".to_string(),
            Step::SearchGames => "Part of a game's name".to_string(),
            Step::RenameBackup => "A name for this backup, blank for its date".to_string(),
            Step::Password => format!("RetroAchievements password for {}", self.user),
            // `user` holds the service's name
            Step::AiKey => format!("Your {} API key", self.user),
            Step::AiModel => format!("{} model, blank for its default", self.user),
            Step::ScraperUser => "ScreenScraper user name".to_string(),
            Step::ScraperPassword => format!("ScreenScraper password for {}", self.user),
        }
    }
}

/// An options panel while it is open, the row the cursor is on, and the keyboard while it is
/// up for the account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OptionsScreen {
    pub page: OptionsPage,
    pub row: OptionRow,
    pub typing: Option<SignIn>,
    /// B goes back from this step of the setup, opened from Settings rather than on first boot.
    pub back: bool,
}

impl OptionsScreen {
    pub fn new(page: OptionsPage) -> Self {
        OptionsScreen {
            page,
            row: page
                .rows()
                .iter()
                .copied()
                .find(|r| !r.shown_only())
                .unwrap_or(OptionRow::FolderUse),
            typing: None,
            back: false,
        }
    }
}

/// What a panel shows: its title, each row's name and value, the lit row and its note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OptionsView {
    pub title: &'static str,
    /// Each row in view, its name and its value.
    pub lines: Vec<(OptionRow, String, String)>,
    pub lit: usize,
    /// The lit row's note: what it does, or for RetroAchievements who is signed in.
    pub note: String,
    /// The list goes on past the rows in view: above them, and below.
    pub above: bool,
    pub below: bool,
    /// A QR code under the rows, as PASTE KEY shows.
    pub qr: Option<crate::hint::Qr>,
    /// A line under the note: where a computer's browser finds the QR code's page.
    pub web: Option<String>,
}

/// How Sort Games says which order it is.
fn sort_word(by_play: bool) -> &'static str {
    if by_play {
        "PLAY TIME"
    } else {
        "NAME"
    }
}

fn on_off(on: bool) -> String {
    if on { "ON" } else { "OFF" }.to_string()
}

/// A menu volume one up or down, held between 1 and the top rather than wrapping round.
fn volume_step(at: u8, right: bool) -> u8 {
    match right {
        true => (at + 1).min(MENU_VOLUME_MAX),
        false => at.saturating_sub(1).max(1),
    }
}

fn step<T: Copy + PartialEq>(items: &[T], at: T, right: bool) -> T {
    let n = items.len();
    let i = items.iter().position(|x| *x == at).unwrap_or(0);
    items[if right { (i + 1) % n } else { (i + n - 1) % n }]
}

/// A relay's name as the panel prints it, by its place in RetroArch's list.
pub fn relay_word(relay: u8) -> &'static str {
    match crate::netplay_lobby::RELAYS.get(relay as usize).copied() {
        Some("nyc") => "NEW YORK",
        Some("madrid") => "MADRID",
        Some("saopaulo") => "SAO PAULO",
        Some("singapore") => "SINGAPORE",
        _ => "MADRID",
    }
}

impl App {}
