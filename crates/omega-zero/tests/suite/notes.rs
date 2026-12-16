//! Every note a Settings panel or the in-game menu says of a row, as written in the code: each on
//! one line of the panel's well, clear of the arrows a list longer than the panel puts at the
//! note's end, so none is cut short with "…". The notes built as the screen is drawn (a game's
//! name, how long ago, a NAS's) are each fitted where they are made.

use omega_ui::kit::pixel::text_width;
use omega_zero::options::OptionsPage;
use omega_zero::pause_menu::{note_room, PausePage};

const OPTIONS_PAGES: [OptionsPage; 23] = [
    OptionsPage::Display,
    OptionsPage::Gameplay,
    OptionsPage::Shelf,
    OptionsPage::Achievements,
    OptionsPage::Emulators,
    OptionsPage::Online,
    OptionsPage::Saves,
    OptionsPage::SavesGames,
    OptionsPage::GameSaves,
    OptionsPage::SaveMenu,
    OptionsPage::StatesMenu,
    OptionsPage::Backup,
    OptionsPage::Nas,
    OptionsPage::Folder,
    OptionsPage::Restore,
    OptionsPage::Headphones,
    OptionsPage::Sound,
    OptionsPage::Friends,
    OptionsPage::Hints,
    OptionsPage::HintKey,
    OptionsPage::SetupTime,
    OptionsPage::SetupCheevos,
    OptionsPage::SetupName,
];

const PAUSE_PAGES: [PausePage; 13] = [
    PausePage::Main,
    PausePage::Settings,
    PausePage::Screen,
    PausePage::Gameplay,
    PausePage::Controls,
    PausePage::Achievements,
    PausePage::List,
    PausePage::Headphones,
    PausePage::Networks,
    PausePage::Devices,
    PausePage::Hint,
    PausePage::HintPhone,
    PausePage::HintAnswer,
];

/// The note's room with a scrolling list's arrows at its end, the narrowest it gets.
fn room() -> u32 {
    note_room() - 24
}

#[test]
fn every_settings_rows_note_fits_one_line() {
    for page in OPTIONS_PAGES {
        for row in page.rows() {
            let note = row.note();
            assert!(
                text_width(note) <= room(),
                "{page:?}'s {row:?}: {note:?} is {} wide, {} fit",
                text_width(note),
                room()
            );
            assert!(
                !note.ends_with('.'),
                "{row:?}: {note:?} ends in a full stop"
            );
        }
    }
}

#[test]
fn every_game_menu_rows_note_fits_one_line() {
    for page in PAUSE_PAGES {
        for row in page.rows() {
            let note = row.note();
            assert!(
                text_width(note) <= room(),
                "{page:?}'s {row:?}: {note:?} is {} wide, {} fit",
                text_width(note),
                room()
            );
            assert!(
                !note.ends_with('.'),
                "{row:?}: {note:?} ends in a full stop"
            );
        }
    }
}
