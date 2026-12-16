//! Settings › Saves as it is used: SAVES lists the systems with games that have anything on the
//! card, and a search finds a game by name; a game has its Save and its Save States, each a
//! panel of its own; and whatever can lose something asks first, B NO and A YES.

use crate::common;

use common::{boot, tmp_root_with_carts};
use omega_input::{Action, Btn};
use omega_store::{Core, Platform, StateRing};
use omega_ui::SettingsRow;
use omega_zero::app::App;
use omega_zero::options::OptionRow;
use omega_zero::save_manager::{self, Game};
use omega_zero::screens::bar::Actions;

fn press(a: &mut App, btn: Btn) {
    a.apply(Action::GbaDown(btn));
    a.apply(Action::GbaUp(btn));
    a.finish_slide();
}

fn title(a: &App) -> &'static str {
    a.options_view().expect("a panel").title
}

fn lit(a: &App) -> OptionRow {
    let v = a.options_view().expect("a panel");
    v.lines[v.lit].0
}

fn rows(a: &App) -> Vec<(OptionRow, String, String)> {
    a.options_view().expect("a panel").lines
}

fn note(a: &App) -> String {
    a.options_view().expect("a panel").note
}

fn down_to(a: &mut App, row: OptionRow) {
    for _ in 0..24 {
        if lit(a) == row {
            return;
        }
        press(a, Btn::Down);
    }
    panic!("Down never reached {row:?} in {:?}", rows(a));
}

/// Settings > Saves.
fn open_saves(a: &mut App) {
    a.apply(Action::QuickMenu);
    for _ in 0..12 {
        if a.settings_row() == Some(SettingsRow::Backup) {
            break;
        }
        press(a, Btn::Down);
    }
    assert_eq!(a.settings_row(), Some(SettingsRow::Backup));
    press(a, Btn::A);
}

/// Settings > Saves > Game Boy Advance > Emerald.
fn open_emerald(a: &mut App) {
    open_saves(a);
    down_to(a, OptionRow::SavesSystem(Platform::Gba));
    press(a, Btn::A);
    assert_eq!(title(a), "GAMES");
    down_to(a, OptionRow::SavesGame(0));
    press(a, Btn::A);
    assert_eq!(title(a), "GAME");
}

fn emerald() -> Game {
    Game {
        platform: Platform::Gba,
        stem: "Emerald".into(),
        code: String::new(),
    }
}

/// A card with Emerald saved and a resume state for it, and Fusion with nothing.
fn card() -> tempfile::TempDir {
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    let sav = d.path().join("Saves/GBA/Emerald.sav");
    std::fs::create_dir_all(sav.parent().unwrap()).unwrap();
    std::fs::write(&sav, b"badge eight").unwrap();
    StateRing::new(d.path(), Platform::Gba, Core::Mgba, "Emerald")
        .write_resume(b"at the league")
        .unwrap();
    d
}

#[test]
fn saves_lists_the_nas_a_search_and_the_systems_with_anything_saved() {
    let d = card();
    let mut a = boot(d.path());
    assert_eq!(SettingsRow::Backup.label(), "Saves");
    open_saves(&mut a);
    assert_eq!(title(&a), "SAVES");
    let shown = rows(&a);
    assert_eq!(
        shown[..6],
        [
            (OptionRow::SavesNas, "NAS Backup".into(), "OFF".into()),
            (OptionRow::SavesSearch, "Search Games".into(), String::new()),
            (OptionRow::SavesSort, "Saves Order".into(), "NAME".into()),
            (
                OptionRow::SavesAutoBackup,
                "Auto Backup".into(),
                "KEEP 5".into()
            ),
            (
                OptionRow::SavesBackUpAll,
                "Back Up All Saves".into(),
                String::new()
            ),
            (
                OptionRow::SavesSystem(Platform::Gba),
                "Game Boy Advance".into(),
                "1 GAME".into()
            ),
        ],
        "Fusion has nothing, and is not counted"
    );
    // the room on the card closes the list, where the card can be asked
    if let Some((row, label, value)) = shown.get(6) {
        assert_eq!(
            (*row, label.as_str()),
            (OptionRow::SavesCardSpace, "Card Space")
        );
        assert!(value.ends_with(" FREE"), "{value}");
    }
    // a system lists its games, each with its save's size
    down_to(&mut a, OptionRow::SavesSystem(Platform::Gba));
    press(&mut a, Btn::A);
    assert_eq!(
        rows(&a),
        [(OptionRow::SavesGame(0), "Emerald".into(), "11 B".into())]
    );
    // NAS Backup opens SAVE BACKUP, and B comes back to it
    press(&mut a, Btn::B);
    down_to(&mut a, OptionRow::SavesNas);
    press(&mut a, Btn::A);
    assert_eq!(title(&a), "SAVE BACKUP");
    press(&mut a, Btn::B);
    assert_eq!(title(&a), "SAVES");
    assert_eq!(lit(&a), OptionRow::SavesNas);
}

#[test]
fn a_search_finds_a_game_by_part_of_its_name_in_any_case() {
    let d = card();
    let mut a = boot(d.path());
    open_saves(&mut a);
    a.search_typed("MER");
    a.finish_slide();
    assert_eq!(title(&a), "GAMES");
    assert_eq!(rows(&a)[0].1, "Emerald");
    // and says so when none matches
    press(&mut a, Btn::B);
    a.search_typed("zelda");
    a.finish_slide();
    assert_eq!(lit(&a), OptionRow::SavesNoMatch);
    assert!(note(&a).contains("zelda"), "{}", note(&a));
}

#[test]
fn a_game_has_its_save_and_its_states_each_in_a_panel_of_its_own() {
    let d = card();
    let mut a = boot(d.path());
    open_emerald(&mut a);
    assert_eq!(
        rows(&a),
        [
            (OptionRow::GameSaveMenu, "Save".into(), "11 B".into()),
            (OptionRow::GameStatesMenu, "Save States".into(), "1".into()),
        ]
    );
    assert_eq!(
        note(&a),
        "Emerald",
        "a game not played since the count began"
    );

    press(&mut a, Btn::A);
    assert_eq!(title(&a), "SAVE");
    assert_eq!(
        rows(&a).iter().map(|r| r.0).collect::<Vec<_>>(),
        [OptionRow::GameSave, OptionRow::GameBackUp]
    );
    assert_eq!(rows(&a)[0].1, "Current Save");
    assert!(note(&a).starts_with("Saved "), "{}", note(&a));
    // what X does is the bar's to say, not the note's
    assert_eq!(a.bar_hints(a.phase()), [omega_zero::screens::bar::DELETE]);

    press(&mut a, Btn::B);
    down_to(&mut a, OptionRow::GameStatesMenu);
    press(&mut a, Btn::A);
    assert_eq!(title(&a), "STATES");
    assert_eq!(rows(&a)[0].1, "Resume Point");
}

#[test]
fn backups_stand_under_their_heading_named_for_when_they_were_made() {
    let d = card();
    let mut a = boot(d.path());
    open_emerald(&mut a);
    press(&mut a, Btn::A);
    down_to(&mut a, OptionRow::GameBackUp);
    press(&mut a, Btn::A);
    assert_eq!(save_manager::backups(d.path(), &emerald()).len(), 1);
    assert_eq!(
        rows(&a).iter().map(|r| r.0).collect::<Vec<_>>(),
        [
            OptionRow::GameSave,
            OptionRow::GameBackUp,
            OptionRow::GameBackupsHeading,
            OptionRow::GameBackup(0),
        ]
    );
    assert_eq!(rows(&a)[2].1, "Backups");
    assert!(rows(&a)[3].1.contains(", "), "{:?}", rows(&a)[3]);
    // the cursor passes over the heading
    press(&mut a, Btn::Down);
    assert_eq!(
        lit(&a),
        OptionRow::GameBackup(0),
        "the cursor stood on the heading"
    );
    assert_eq!(note(&a), "A renames it");
    assert_eq!(
        a.bar_hints(a.phase()),
        [
            omega_zero::screens::bar::RESTORE,
            omega_zero::screens::bar::DELETE
        ]
    );
}

#[test]
fn a_on_a_backup_names_it_on_the_keyboard_and_a_blank_name_goes_back_to_its_date() {
    let d = card();
    let mut a = boot(d.path());
    open_emerald(&mut a);
    press(&mut a, Btn::A);
    down_to(&mut a, OptionRow::GameBackUp);
    press(&mut a, Btn::A);
    down_to(&mut a, OptionRow::GameBackup(0));
    let dated = rows(&a)[3].1.clone();

    press(&mut a, Btn::A);
    let prompt = a.typing().map(|t| t.prompt);
    assert_eq!(
        prompt.as_deref(),
        Some("A name for this backup, blank for its date")
    );
    press(&mut a, Btn::A);
    press(&mut a, Btn::A);
    let typed = a.typing().unwrap().keys.text.clone();
    press(&mut a, Btn::Start);
    assert!(a.typing().is_none(), "the keyboard stayed up");
    let stamp = save_manager::backups(d.path(), &emerald())[0].clone();
    assert_eq!(
        save_manager::backup_name(d.path(), &emerald(), &stamp).as_deref(),
        Some(typed.as_str())
    );
    assert_eq!(rows(&a)[3].1, typed, "the row did not take the name");
    assert!(note(&a).starts_with("Made "), "{}", note(&a));

    // the keyboard opens on the name; rubbed out and given, the backup is dated again
    press(&mut a, Btn::A);
    assert_eq!(a.typing().unwrap().keys.text, typed);
    for _ in 0..typed.chars().count() {
        press(&mut a, Btn::B);
    }
    press(&mut a, Btn::Start);
    assert_eq!(
        save_manager::backup_name(d.path(), &emerald(), &stamp),
        None
    );
    assert_eq!(rows(&a)[3].1, dated);
}

#[test]
fn y_restores_a_backup_after_asking_and_keeps_the_save_it_replaced() {
    let d = card();
    let mut a = boot(d.path());
    open_emerald(&mut a);
    press(&mut a, Btn::A);
    down_to(&mut a, OptionRow::GameBackUp);
    press(&mut a, Btn::A);
    let sav = d.path().join("Saves/GBA/Emerald.sav");
    std::fs::write(&sav, b"lost the rival fight").unwrap();
    down_to(&mut a, OptionRow::GameBackup(0));

    press(&mut a, Btn::Y);
    // asked first, over the rows, the bar's actions B NO and A YES
    assert_eq!(a.bar_place().map(|b| b.actions), Some(Actions::YesNo));
    assert!(a.asking().is_some());
    assert_eq!(std::fs::read(&sav).unwrap(), b"lost the rival fight");
    press(&mut a, Btn::B);
    assert!(a.asking().is_none(), "B left the question up");
    assert_eq!(std::fs::read(&sav).unwrap(), b"lost the rival fight");

    press(&mut a, Btn::Y);
    press(&mut a, Btn::A);
    assert_eq!(std::fs::read(&sav).unwrap(), b"badge eight");
    assert_eq!(save_manager::backups(d.path(), &emerald()).len(), 2);
    let ring = StateRing::new(d.path(), Platform::Gba, Core::Mgba, "Emerald");
    assert!(!ring.has_resume(), "the resume state was not set aside");
}

#[test]
fn x_deletes_a_backup_after_asking() {
    let d = card();
    let mut a = boot(d.path());
    open_emerald(&mut a);
    press(&mut a, Btn::A);
    down_to(&mut a, OptionRow::GameBackUp);
    press(&mut a, Btn::A);
    down_to(&mut a, OptionRow::GameBackup(0));
    press(&mut a, Btn::X);
    assert!(a.asking().is_some(), "X deleted it without asking");
    press(&mut a, Btn::A);
    assert!(save_manager::backups(d.path(), &emerald()).is_empty());
    assert!(
        d.path().join("Saves/GBA/Emerald.sav").exists(),
        "the save went too"
    );
}

#[test]
fn x_deletes_a_state_and_y_makes_one_the_game_resumes_from() {
    let d = card();
    StateRing::new(d.path(), Platform::Gba, Core::Mgba, "Emerald")
        .push(b"before the elite four", b"png", "2026-11-12_10-00-00")
        .unwrap();
    let mut a = boot(d.path());
    open_emerald(&mut a);
    down_to(&mut a, OptionRow::GameStatesMenu);
    press(&mut a, Btn::A);
    let ring = StateRing::new(d.path(), Platform::Gba, Core::Mgba, "Emerald");

    // the saved state, made the resume point; the one before is set aside
    down_to(&mut a, OptionRow::GameState(1));
    press(&mut a, Btn::Y);
    assert!(a.asking().is_some(), "Y did it without asking");
    press(&mut a, Btn::A);
    assert_eq!(
        ring.read_resume().unwrap().as_deref(),
        Some(&b"before the elite four"[..])
    );
    assert_eq!(ring.set_aside().len(), 1);

    // the resume point is deleted with X, asked first
    down_to(&mut a, OptionRow::GameState(0));
    press(&mut a, Btn::X);
    press(&mut a, Btn::A);
    assert!(!ring.has_resume(), "the state stayed");
}

#[test]
fn x_on_the_current_save_deletes_it_after_asking_and_keeps_it_as_a_backup() {
    let d = card();
    let mut a = boot(d.path());
    open_emerald(&mut a);
    press(&mut a, Btn::A);
    press(&mut a, Btn::X);
    assert!(d.path().join("Saves/GBA/Emerald.sav").exists());
    press(&mut a, Btn::A);
    assert!(!d.path().join("Saves/GBA/Emerald.sav").exists());
    assert_eq!(save_manager::backups(d.path(), &emerald()).len(), 1);
    assert_eq!(rows(&a)[0].2, "NO SAVE");
}

#[test]
fn a_backup_is_named_for_when_it_was_made_on_either_clock() {
    use omega_zero::saves_settings::made_at;
    assert_eq!(made_at("2026-11-12_16-40-05", true), "Nov 12, 2026, 16:40");
    assert_eq!(
        made_at("2026-11-12_16-40-05", false),
        "Nov 12, 2026, 4:40 PM"
    );
    assert_eq!(
        made_at("2026-01-03_00-05-00", false),
        "Jan 3, 2026, 12:05 AM"
    );
}

#[test]
fn auto_backup_steps_how_many_each_game_keeps() {
    let d = card();
    let mut a = boot(d.path());
    open_saves(&mut a);
    down_to(&mut a, OptionRow::SavesAutoBackup);
    press(&mut a, Btn::A);
    assert!(
        omega_store::read_app_state(d.path()).auto_backups == 10,
        "KEEP 10 was not kept"
    );
    // a number stops at its ends: A leaves 10 as it is, and Left steps back down to OFF
    press(&mut a, Btn::A);
    assert_eq!(omega_store::read_app_state(d.path()).auto_backups, 10);
    for _ in 0..5 {
        press(&mut a, Btn::Left);
    }
    assert_eq!(omega_store::read_app_state(d.path()).auto_backups, 0);
    assert_eq!(
        rows(&a)
            .iter()
            .find(|r| r.0 == OptionRow::SavesAutoBackup)
            .unwrap()
            .2,
        "OFF"
    );
}

#[test]
fn back_up_all_saves_keeps_a_copy_of_every_save() {
    let d = card();
    let mut a = boot(d.path());
    open_saves(&mut a);
    down_to(&mut a, OptionRow::SavesBackUpAll);
    press(&mut a, Btn::A);
    assert_eq!(save_manager::backups(d.path(), &emerald()).len(), 1);
}

#[test]
fn x_on_save_states_deletes_every_state_after_asking() {
    let d = card();
    StateRing::new(d.path(), Platform::Gba, Core::Mgba, "Emerald")
        .push(b"one", b"png", "2026-11-12_10-00-00")
        .unwrap();
    let mut a = boot(d.path());
    open_emerald(&mut a);
    down_to(&mut a, OptionRow::GameStatesMenu);
    press(&mut a, Btn::X);
    assert!(a.asking().is_some(), "X deleted them without asking");
    press(&mut a, Btn::A);
    let ring = StateRing::new(d.path(), Platform::Gba, Core::Mgba, "Emerald");
    assert!(!ring.has_resume());
    assert!(ring.list().unwrap().is_empty());
    assert_eq!(rows(&a)[1].2, "NONE");
}

#[test]
fn a_search_says_which_system_each_game_is() {
    let d = card();
    let mut a = boot(d.path());
    open_saves(&mut a);
    a.search_typed("emer");
    a.finish_slide();
    assert_eq!(rows(&a)[0].2, "GBA 11 B");
}

#[test]
fn a_long_list_marks_the_rows_above_and_below_the_panel() {
    let names: Vec<String> = (0..20).map(|i| format!("Game {i:02}")).collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let d = tmp_root_with_carts(&refs);
    for n in &names {
        let sav = d.path().join(format!("Saves/GBA/{n}.sav"));
        std::fs::create_dir_all(sav.parent().unwrap()).unwrap();
        std::fs::write(sav, b"s").unwrap();
    }
    let mut a = boot(d.path());
    open_saves(&mut a);
    down_to(&mut a, OptionRow::SavesSystem(Platform::Gba));
    press(&mut a, Btn::A);
    let v = a.options_view().unwrap();
    assert!(
        !v.above && v.below,
        "the top of a long list: {} {}",
        v.above,
        v.below
    );
    for _ in 0..19 {
        press(&mut a, Btn::Down);
    }
    let v = a.options_view().unwrap();
    assert!(
        v.above && !v.below,
        "the end of a long list: {} {}",
        v.above,
        v.below
    );
}

#[test]
fn sizes_read_in_the_unit_that_suits_them() {
    use omega_zero::saves_settings::size;
    assert_eq!(size(512), "512 B");
    assert_eq!(size(128 * 1024), "128 KB");
    assert_eq!(size(40 * 1024 * 1024), "40.0 MB");
    assert_eq!(size(29 * 1024 * 1024 * 1024), "29.0 GB");
}

#[test]
fn sort_games_lists_a_systems_games_by_name_or_the_most_played_first() {
    let d = tmp_root_with_carts(&["Alpha", "Beta", "Gamma"]);
    for stem in ["Alpha", "Beta", "Gamma"] {
        let sav = d.path().join(format!("Saves/GBA/{stem}.sav"));
        std::fs::create_dir_all(sav.parent().unwrap()).unwrap();
        std::fs::write(&sav, b"a save").unwrap();
    }
    std::fs::write(
        d.path().join(omega_zero::play_log::FILE),
        "gba/Beta\t100\ngba/Gamma\t500\n",
    )
    .unwrap();
    let mut a = boot(d.path());
    let listed = |a: &mut App| {
        down_to(a, OptionRow::SavesSystem(Platform::Gba));
        press(a, Btn::A);
        let names: Vec<String> = rows(a).into_iter().map(|r| r.1).collect();
        press(a, Btn::B);
        names
    };
    open_saves(&mut a);
    assert_eq!(listed(&mut a), ["Alpha", "Beta", "Gamma"]);
    down_to(&mut a, OptionRow::SavesSort);
    press(&mut a, Btn::A);
    assert!(omega_store::read_app_state(d.path()).saves_by_play);
    assert_eq!(
        rows(&a)
            .iter()
            .find(|r| r.0 == OptionRow::SavesSort)
            .unwrap()
            .2,
        "PLAY TIME"
    );
    // the most played first, and one never played after them
    assert_eq!(listed(&mut a), ["Gamma", "Beta", "Alpha"]);
}
