use crate::common;

use common::tmp_root;
use omega_store::{
    app_state_text, atomic_write, read_app_state, read_replaced, replace_write, write_app_state,
    AppState, BackdropStyle, Font, Platform, ScreenFilter, BACKDROP_COLOURS, FF_SPEEDS,
    FF_SPEED_DEFAULT,
};
use tempfile::tempdir;

#[test]
fn atomic_write_leaves_no_partial_file_and_no_temp_behind() {
    let d = tempdir().unwrap();
    let p = d.path().join("x.bin");
    atomic_write(&p, b"first").unwrap();
    atomic_write(&p, &vec![7u8; 4_000_000]).unwrap();
    assert_eq!(std::fs::read(&p).unwrap().len(), 4_000_000);
    let strays: Vec<_> = std::fs::read_dir(d.path())
        .unwrap()
        .filter_map(std::result::Result::ok)
        .filter(|e| e.file_name() != "x.bin")
        .collect();
    assert!(strays.is_empty(), "temp files left behind: {strays:?}");
}

#[test]
fn a_file_set_aside_by_power_lost_mid_replace_is_read_and_then_put_back() {
    let d = tempdir().unwrap();
    let p = d.path().join("resume.state");
    // power lost after the old file was renamed aside and before the new one was renamed in
    std::fs::write(d.path().join(".resume.state.old"), b"before").unwrap();
    assert_eq!(read_replaced(&p).unwrap(), b"before");

    replace_write(&p, b"after").unwrap();
    assert_eq!(std::fs::read(&p).unwrap(), b"after");
    let names: Vec<_> = std::fs::read_dir(d.path())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names, ["resume.state"], "something was left beside it");
}

#[test]
fn a_whole_file_wins_over_one_left_aside() {
    let d = tempdir().unwrap();
    let p = d.path().join("x.sav");
    std::fs::write(&p, b"whole").unwrap();
    std::fs::write(d.path().join(".x.sav.old"), b"older").unwrap();
    assert_eq!(read_replaced(&p).unwrap(), b"whole");
    replace_write(&p, b"newer").unwrap();
    assert_eq!(std::fs::read(&p).unwrap(), b"newer");
    assert!(
        !d.path().join(".x.sav.old").exists(),
        "the older one was kept"
    );
}

#[test]
fn a_name_the_card_accepts_is_a_name_that_can_be_written() {
    let d = tempdir().unwrap();
    for len in [8usize, 100, 200, 239, 240, 245, 250, 251] {
        let p = d.path().join(format!("{}.sav", "a".repeat(len)));
        if std::fs::write(&p, b"control").is_err() {
            continue;
        }
        atomic_write(&p, b"save")
            .unwrap_or_else(|e| panic!("{len} character name: {e}, and a plain write took it"));
        assert_eq!(std::fs::read(&p).unwrap(), b"save");
    }
}

#[test]
fn a_long_multibyte_name_is_written_rather_than_panicking() {
    let d = tempdir().unwrap();
    for pad in 0..3 {
        let p = d
            .path()
            .join(format!("{}{}.sav", "x".repeat(pad), "ポ".repeat(82)));
        if std::fs::write(&p, b"control").is_err() {
            continue;
        }
        atomic_write(&p, b"save")
            .unwrap_or_else(|e| panic!("a Japanese cart name, pad {pad}: {e}"));
        assert_eq!(std::fs::read(&p).unwrap(), b"save");
    }
}

#[test]
fn corrupt_app_state_reads_as_default_rather_than_panicking() {
    let d = tmp_root();
    std::fs::write(
        d.path().join("Config/omega-zero.state"),
        b"\x00\xff not json",
    )
    .unwrap();
    assert_eq!(read_app_state(d.path()), AppState::default());
}

#[test]
fn app_state_round_trips_including_a_stem_with_an_equals_sign() {
    let d = tmp_root();
    let s = AppState {
        cart: Some("Cheats = On".into()),
        brightness: 3,
        blue_light: 9,
        volume: 71,
        muted: true,
        clock_set: true,
        utc_offset_min: 0,
        ..AppState::default()
    };
    write_app_state(d.path(), &s).unwrap();
    assert_eq!(read_app_state(d.path()), s);
}

#[test]
fn a_app_state_missing_a_key_reads_as_default_not_half_populated() {
    let d = tmp_root();
    std::fs::write(
        d.path().join("Config/omega-zero.state"),
        "cart=Emerald\nbrightness=3\nblue_light=1\n",
    )
    .unwrap();
    assert_eq!(read_app_state(d.path()), AppState::default());
}

#[test]
fn an_out_of_range_level_reads_as_default() {
    let d = tmp_root();
    for body in [
        "cart=\nbrightness=10\nblue_light=1\nvolume=50\n",
        "cart=\nbrightness=3\nblue_light=10\nvolume=50\n",
        "cart=\nbrightness=3\nblue_light=1\nvolume=101\n",
    ] {
        std::fs::write(d.path().join("Config/omega-zero.state"), body).unwrap();
        assert_eq!(
            read_app_state(d.path()),
            AppState::default(),
            "accepted {body:?}"
        );
    }
}

#[test]
fn a_first_boot_is_neither_dark_nor_silent() {
    let d = tmp_root();
    let s = read_app_state(d.path());
    assert!(s.cart.is_none());
    assert!(s.brightness > 0, "boots with the backlight off");
    assert!(s.volume > 0, "boots muted");
}

#[test]
fn app_state_round_trips_a_negative_utc_offset() {
    let d = tmp_root();
    let s = AppState {
        cart: None,
        brightness: 5,
        blue_light: 0,
        volume: 60,
        muted: false,
        clock_set: true,
        utc_offset_min: -450,
        ..AppState::default()
    };
    write_app_state(d.path(), &s).unwrap();
    assert_eq!(read_app_state(d.path()).utc_offset_min, -450);
}

#[test]
fn a_line_the_reader_does_not_know_is_skipped() {
    let d = tmp_root();
    std::fs::write(
        d.path().join("Config/omega-zero.state"),
        "cart=Emerald\nbrightness=3\nfrom_a_later_build=7\nblue_light=1\nvolume=40\nmuted=1\n\
         no equals sign at all\nclock_set=1\nutc_offset_min=-300\n",
    )
    .unwrap();
    let s = read_app_state(d.path());
    assert_eq!(
        s.cart.as_deref(),
        Some("Emerald"),
        "the file was thrown away"
    );
    assert_eq!(
        (
            s.brightness,
            s.blue_light,
            s.volume,
            s.muted,
            s.clock_set,
            s.utc_offset_min
        ),
        (3, 1, 40, true, true, -300)
    );
}

#[test]
fn a_first_boot_rumbles_and_fast_forwards_silently_at_the_default() {
    let s = AppState::default();
    assert!(s.rumble, "boots with the motor off");
    assert_eq!(s.ff_speed, FF_SPEED_DEFAULT);
    assert!(!s.ff_sound, "boots with fast forward audible");
    assert!(!s.colour_correction, "boots with the picture tinted");
    assert!(!s.wifi, "boots with the radio on");
}

#[test]
fn a_card_from_before_the_settings_keeps_all_its_values() {
    let d = tmp_root();
    std::fs::write(
        d.path().join("Config/omega-zero.state"),
        "cart=Emerald\nbrightness=3\nblue_light=1\nvolume=40\nmuted=1\nclock_set=1\nutc_offset_min=-300\n",
    )
    .unwrap();
    assert_eq!(
        read_app_state(d.path()),
        AppState {
            cart: Some("Emerald".into()),
            cart_platform: None,
            brightness: 3,
            blue_light: 1,
            volume: 40,
            volume_hp: 40,
            muted: true,
            muted_hp: true,
            clock_set: true,
            utc_offset_min: -300,
            rumble: true,
            ff_speed: FF_SPEED_DEFAULT,
            ff_sound: false,
            colour_correction: false,
            screen_filter: ScreenFilter::Lcd,
            wifi: false,
            ssh: true,
            bluetooth: false,
            backdrop: None,
            backdrop_moving: true,
            backdrop_colour: 0,
            font: Font::Bold,
            ..AppState::default()
        }
    );
}

#[test]
fn the_quick_menu_settings_round_trip_as_their_own_lines() {
    let d = tmp_root();
    let s = AppState {
        clock_set: true,
        rumble: false,
        ff_speed: 2,
        ff_sound: true,
        colour_correction: true,
        wifi: true,
        ..AppState::default()
    };
    write_app_state(d.path(), &s).unwrap();
    assert_eq!(read_app_state(d.path()), s);
    let text = std::fs::read_to_string(d.path().join("Config/omega-zero.state")).unwrap();
    for line in [
        "rumble=0",
        "ff_speed=2",
        "ff_sound=1",
        "colour_correction=1",
        "wifi=1",
    ] {
        assert!(text.lines().any(|l| l == line), "no {line} in {text:?}");
    }
}

#[test]
fn every_screen_filter_round_trips_as_its_own_word() {
    for (filter, word) in [
        (ScreenFilter::Lcd, "screen_filter=lcd"),
        (ScreenFilter::Grid, "screen_filter=grid"),
        (ScreenFilter::Off, "screen_filter=off"),
    ] {
        let d = tmp_root();
        let s = AppState {
            clock_set: true,
            screen_filter: filter,
            ..AppState::default()
        };
        write_app_state(d.path(), &s).unwrap();
        assert_eq!(read_app_state(d.path()), s, "{word} did not come back");
        let text = std::fs::read_to_string(d.path().join("Config/omega-zero.state")).unwrap();
        assert!(text.lines().any(|l| l == word), "no {word} in {text:?}");
    }
}

#[test]
fn a_card_from_before_the_filter_draws_the_lcd_it_always_did() {
    let d = tmp_root();
    std::fs::write(
        d.path().join("Config/omega-zero.state"),
        "cart=
brightness=5
blue_light=0
volume=60
muted=0
clock_set=1
utc_offset_min=0
",
    )
    .unwrap();
    assert_eq!(read_app_state(d.path()).screen_filter, ScreenFilter::Lcd);
}

#[test]
fn every_speed_the_row_offers_round_trips_as_its_own_number() {
    for speed in FF_SPEEDS {
        let d = tmp_root();
        let s = AppState {
            clock_set: true,
            ff_speed: speed,
            ..AppState::default()
        };
        write_app_state(d.path(), &s).unwrap();
        assert_eq!(read_app_state(d.path()), s, "{speed}x did not come back");
        let text = std::fs::read_to_string(d.path().join("Config/omega-zero.state")).unwrap();
        let want = format!("ff_speed={speed}");
        assert!(text.lines().any(|l| l == want), "no {want} in {text:?}");
    }
}

#[test]
fn an_older_build_reads_the_new_speed_as_its_own_default() {
    for speed in FF_SPEEDS.iter().filter(|&&n| n > 4) {
        assert!(
            !(2..=4).contains(speed),
            "{speed}x is inside the range an older build accepts, so it would read as a speed"
        );
    }
    assert_eq!(AppState::default().ff_speed, FF_SPEED_DEFAULT);
    assert!(
        FF_SPEEDS.contains(&FF_SPEED_DEFAULT),
        "the default is not one of the speeds the row offers"
    );
}

#[test]
fn an_out_of_range_setting_falls_back_to_its_default() {
    let d = tmp_root();
    let known = "cart=Emerald\nbrightness=3\nblue_light=1\nvolume=40\nmuted=0\nclock_set=1\nutc_offset_min=0\n";
    for bad in [
        "rumble=2\nff_speed=5\nff_sound=9\n",
        "rumble=\nff_speed=1\nff_sound=on\n",
        "rumble=-1\nff_speed=7\nff_sound=-1\n",
        "ff_speed=x\n",
        "colour_correction=2\n",
        "colour_correction=\n",
        "colour_correction=Auto\n",
        "wifi=2\n",
        "wifi=on\n",
        "ff_speed=5\n",
        "ff_speed=7\n",
        "ff_speed=8\n",
        "ff_speed=255\n",
    ] {
        std::fs::write(
            d.path().join("Config/omega-zero.state"),
            format!("{known}{bad}"),
        )
        .unwrap();
        let s = read_app_state(d.path());
        assert_eq!(
            (
                s.rumble,
                s.ff_speed,
                s.ff_sound,
                s.colour_correction,
                s.wifi
            ),
            (true, FF_SPEED_DEFAULT, false, false, false),
            "accepted {bad:?}"
        );
        assert_eq!(
            (s.cart.as_deref(), s.brightness, s.volume, s.clock_set),
            (Some("Emerald"), 3, 40, true),
            "{bad:?} took the rest of the card with it"
        );
    }
}

#[test]
fn every_platform_round_trips_as_its_own_line() {
    for platform in Platform::ALL {
        let d = tmp_root();
        let s = AppState {
            cart: Some("Tetris".into()),
            cart_platform: Some(platform),
            clock_set: true,
            ..AppState::default()
        };
        write_app_state(d.path(), &s).unwrap();
        assert_eq!(
            read_app_state(d.path()),
            s,
            "{platform:?} did not come back"
        );
        let text = std::fs::read_to_string(d.path().join("Config/omega-zero.state")).unwrap();
        let want = format!("cart_platform={}", platform.dir_name().to_lowercase());
        assert!(text.lines().any(|l| l == want), "no {want} in {text:?}");
    }
}

#[test]
fn an_empty_slot_writes_an_empty_platform() {
    let d = tmp_root();
    let s = AppState {
        clock_set: true,
        ..AppState::default()
    };
    write_app_state(d.path(), &s).unwrap();
    let text = std::fs::read_to_string(d.path().join("Config/omega-zero.state")).unwrap();
    assert!(
        text.lines().any(|l| l == "cart_platform="),
        "no empty cart_platform line in {text:?}"
    );
    assert_eq!(read_app_state(d.path()).cart_platform, None);
}

#[test]
fn an_unreadable_platform_reads_as_a_card_that_never_said() {
    let d = tmp_root();
    let known = "cart=Tetris\nbrightness=3\nblue_light=1\nvolume=40\nmuted=0\nclock_set=1\nutc_offset_min=0\n";
    // a platform this build cannot name takes its cart with it, so a game of the same name on
    // another system is not put in in its place; an empty one is a card that never said
    for (line, want, cart) in [
        ("cart_platform=\n", None, Some("Tetris")),
        ("cart_platform=nes\n", None, None),
        ("cart_platform=gameboy\n", None, None),
        ("cart_platform=0\n", None, None),
        ("cart_platform=wii\n", None, None),
        ("cart_platform=nds\n", None, None),
        ("cart_platform=GBA\n", Some(Platform::Gba), Some("Tetris")),
        ("cart_platform=Gbc\n", Some(Platform::Gbc), Some("Tetris")),
    ] {
        std::fs::write(
            d.path().join("Config/omega-zero.state"),
            format!("{known}{line}"),
        )
        .unwrap();
        let s = read_app_state(d.path());
        assert_eq!(
            (s.cart_platform, s.cart.as_deref()),
            (want, cart),
            "read {line:?} wrong"
        );
        assert_eq!(
            (s.brightness, s.volume, s.clock_set),
            (3, 40, true),
            "{line:?} took the rest of the card with it"
        );
    }
}

/// A card from 2.8, the last build with the DS: a DS game in and picked, the DS's own settings
/// and its system's shelf. It reads whole, without the DS game, and writes back without what
/// was the DS's.
#[test]
fn a_card_from_before_the_ds_was_removed_reads_without_its_ds_game() {
    let d = tmp_root();
    let text = [
        "cart=Pokemon Platinum\n",
        "cart_platform=nds\n",
        "brightness=4\n",
        "blue_light=2\n",
        "volume=55\n",
        "muted=0\n",
        "clock_set=1\n",
        "utc_offset_min=120\n",
        "shelf=nds\n",
        "picked=Pokemon Platinum\n",
        "picked_platform=nds\n",
        "psp_screen=stretch\n",
        "ds_screen=fit\n",
        "ds_layout=stacked\n",
        "ds_fulldex=0\n",
        "ds_cursor=toggle\n",
        "menu_sounds=0\n",
    ]
    .concat();
    std::fs::write(d.path().join("Config/omega-zero.state"), text).unwrap();
    let s = read_app_state(d.path());
    assert_eq!((s.cart.as_deref(), s.cart_platform), (None, None));
    assert_eq!((s.picked.as_str(), s.picked_platform), ("", None));
    assert_eq!(
        (s.brightness, s.blue_light, s.volume, s.utc_offset_min),
        (4, 2, 55, 120),
        "the DS's lines took the rest of the card with them"
    );
    assert_eq!((s.psp_screen.as_str(), s.menu_sounds), ("stretch", false));
    write_app_state(d.path(), &s).unwrap();
    let written = std::fs::read_to_string(d.path().join("Config/omega-zero.state")).unwrap();
    // (the shelf it was on is kept as words, and with nothing picked boot passes it over)
    assert!(!written.contains("\nds_") && !written.contains("platform=nds"));
    assert!(!written.contains("Platinum"));
    assert_eq!(read_app_state(d.path()), s);
}

/// A game picked on a system this build has stays picked, and one of a system it cannot name
/// does not, whatever is in.
#[test]
fn a_picked_game_of_a_system_this_build_cannot_name_is_not_picked_again() {
    let d = tmp_root();
    let known = "cart=\nbrightness=3\nblue_light=1\nvolume=40\nmuted=0\nclock_set=1\nutc_offset_min=0\npicked=Emerald\n";
    for (line, want, picked) in [
        ("picked_platform=gba\n", Some(Platform::Gba), "Emerald"),
        ("picked_platform=\n", None, "Emerald"),
        ("picked_platform=nds\n", None, ""),
    ] {
        std::fs::write(
            d.path().join("Config/omega-zero.state"),
            format!("{known}{line}"),
        )
        .unwrap();
        let s = read_app_state(d.path());
        assert_eq!(
            (s.picked_platform, s.picked.as_str()),
            (want, picked),
            "read {line:?} wrong"
        );
    }
}

#[test]
fn an_offset_outside_the_range_of_real_zones_reads_as_default() {
    let d = tmp_root();
    for body in [
        "cart=\nbrightness=5\nblue_light=0\nvolume=60\nmuted=0\nclock_set=1\nutc_offset_min=900\n",
        "cart=\nbrightness=5\nblue_light=0\nvolume=60\nmuted=0\nclock_set=1\nutc_offset_min=-780\n",
    ] {
        std::fs::write(d.path().join("Config/omega-zero.state"), body).unwrap();
        assert_eq!(read_app_state(d.path()), AppState::default(), "{body}");
    }
}

#[test]
fn the_background_round_trips_as_its_own_lines() {
    for style in BackdropStyle::ALL {
        for (colour, name) in BACKDROP_COLOURS.iter().enumerate() {
            let d = tmp_root();
            let s = AppState {
                clock_set: true,
                backdrop: Some(style),
                backdrop_moving: colour % 2 == 0,
                backdrop_colour: colour as u8,
                ..AppState::default()
            };
            write_app_state(d.path(), &s).unwrap();
            assert_eq!(read_app_state(d.path()), s);
            let text = std::fs::read_to_string(d.path().join("Config/omega-zero.state")).unwrap();
            assert!(text.contains(&format!("backdrop={}\n", style.key())));
            assert!(text.contains(&format!("backdrop_colour={name}\n")));
        }
    }
}

#[test]
fn a_card_that_never_picked_a_background_reads_as_not_having_picked_one() {
    let d = tmp_root();
    std::fs::write(
        d.path().join("Config/omega-zero.state"),
        "cart=\nbrightness=3\nblue_light=1\nvolume=40\nmuted=0\nclock_set=1\nutc_offset_min=0\n",
    )
    .unwrap();
    let s = read_app_state(d.path());
    assert_eq!(s.backdrop, None);
    assert!(s.backdrop_moving, "a pattern starts out drifting");
    assert_eq!(s.backdrop_colour, 0);
    let d = tmp_root();
    write_app_state(d.path(), &AppState::default()).unwrap();
    assert_eq!(
        read_app_state(d.path()).backdrop,
        None,
        "an empty line picked one"
    );
}

#[test]
fn a_background_the_reader_does_not_know_falls_back_to_the_default() {
    let d = tmp_root();
    std::fs::write(
        d.path().join("Config/omega-zero.state"),
        "cart=\nbrightness=3\nblue_light=1\nvolume=40\nmuted=0\nclock_set=1\nutc_offset_min=0\nbackdrop=plaid\nbackdrop_moving=7\nbackdrop_colour=mauve\n",
    )
    .unwrap();
    let s = read_app_state(d.path());
    assert_eq!(
        (s.backdrop, s.backdrop_moving, s.backdrop_colour),
        (None, true, 0)
    );
    assert_eq!(s.brightness, 3, "a bad background line sank the rest");
}

#[test]
fn the_font_round_trips_as_its_own_line() {
    for font in Font::ALL {
        let d = tmp_root();
        let s = AppState {
            clock_set: true,
            font,
            ..AppState::default()
        };
        write_app_state(d.path(), &s).unwrap();
        assert_eq!(read_app_state(d.path()), s, "{font:?} did not come back");
        let text = std::fs::read_to_string(d.path().join("Config/omega-zero.state")).unwrap();
        let want = format!("font={}", font.key());
        assert!(text.lines().any(|l| l == want), "no {want} in {text:?}");
    }
    assert_eq!(
        Font::ALL.map(Font::key),
        ["bold", "thin"],
        "the keys a card keeps changed"
    );
}

#[test]
fn ssh_round_trips_as_on_or_off() {
    for ssh in [true, false] {
        let d = tmp_root();
        let s = AppState {
            clock_set: true,
            ssh,
            ..AppState::default()
        };
        write_app_state(d.path(), &s).unwrap();
        assert_eq!(read_app_state(d.path()), s, "ssh {ssh} did not come back");
        let text = std::fs::read_to_string(d.path().join("Config/omega-zero.state")).unwrap();
        let want = if ssh { "ssh=on" } else { "ssh=off" };
        assert!(text.lines().any(|l| l == want), "no {want} in {text:?}");
    }
}

#[test]
fn ssh_is_on_unless_the_card_says_off() {
    assert!(AppState::default().ssh, "a first boot switches SSH off");
    let d = tmp_root();
    let known =
        "cart=\nbrightness=3\nblue_light=1\nvolume=40\nmuted=0\nclock_set=1\nutc_offset_min=0\n";
    for (line, on) in [
        ("", true),
        ("ssh=on\n", true),
        ("ssh=off\n", false),
        ("ssh=\n", true),
        ("ssh=0\n", true),
        ("ssh=OFF\n", true),
    ] {
        std::fs::write(
            d.path().join("Config/omega-zero.state"),
            format!("{known}{line}"),
        )
        .unwrap();
        let s = read_app_state(d.path());
        assert_eq!(s.ssh, on, "{line:?}");
        assert_eq!(
            s.brightness, 3,
            "{line:?} took the rest of the card with it"
        );
    }
}

#[test]
fn bluetooth_round_trips_as_on_or_off() {
    for bluetooth in [true, false] {
        let d = tmp_root();
        let s = AppState {
            clock_set: true,
            bluetooth,
            ..AppState::default()
        };
        write_app_state(d.path(), &s).unwrap();
        assert_eq!(
            read_app_state(d.path()),
            s,
            "bluetooth {bluetooth} did not come back"
        );
        let text = std::fs::read_to_string(d.path().join("Config/omega-zero.state")).unwrap();
        let want = if bluetooth {
            "bluetooth=on"
        } else {
            "bluetooth=off"
        };
        assert!(text.lines().any(|l| l == want), "no {want} in {text:?}");
    }
}

#[test]
fn bluetooth_is_off_unless_the_card_says_on() {
    assert!(
        !AppState::default().bluetooth,
        "a first boot switches Bluetooth on"
    );
    let d = tmp_root();
    let known =
        "cart=\nbrightness=3\nblue_light=1\nvolume=40\nmuted=0\nclock_set=1\nutc_offset_min=0\n";
    for (line, on) in [
        ("", false),
        ("bluetooth=on\n", true),
        ("bluetooth=off\n", false),
        ("bluetooth=\n", false),
        ("bluetooth=1\n", false),
        ("bluetooth=ON\n", false),
    ] {
        std::fs::write(
            d.path().join("Config/omega-zero.state"),
            format!("{known}{line}"),
        )
        .unwrap();
        let s = read_app_state(d.path());
        assert_eq!(s.bluetooth, on, "{line:?}");
        assert_eq!(
            s.brightness, 3,
            "{line:?} took the rest of the card with it"
        );
    }
}

#[test]
fn a_font_the_reader_does_not_know_or_never_saw_is_bold() {
    let d = tmp_root();
    let known =
        "cart=\nbrightness=3\nblue_light=1\nvolume=40\nmuted=0\nclock_set=1\nutc_offset_min=0\n";
    for line in ["", "font=\n", "font=Thin\n", "font=light\n", "font=1\n"] {
        std::fs::write(
            d.path().join("Config/omega-zero.state"),
            format!("{known}{line}"),
        )
        .unwrap();
        let s = read_app_state(d.path());
        assert_eq!(s.font, Font::Bold, "read {line:?} as {:?}", s.font);
        assert_eq!(
            s.brightness, 3,
            "{line:?} took the rest of the card with it"
        );
    }
    assert_eq!(AppState::default().font, Font::Bold);
}

#[test]
fn slots_settings_round_trip_and_an_older_card_takes_slots_defaults() {
    let d = tmp_root();
    let s = AppState {
        clock_set: true,
        ff_speed: 0,
        auto_load: false,
        eject_save: false,
        rewind: false,
        turbo: false,
        blending: omega_store::Blending::Ghosting,
        gb_colors: omega_store::GbColors::Palette(omega_store::GbPalette::DEFAULT),
        show_recents: true,
        show_titles: true,
        clock_24h: false,
        lid_off_min: 15,
        ..AppState::default()
    };
    write_app_state(d.path(), &s).unwrap();
    assert_eq!(read_app_state(d.path()), s);
    let text = std::fs::read_to_string(d.path().join("Config/omega-zero.state")).unwrap();
    for line in [
        "auto_load=0",
        "blending=ghosting",
        "gb_palette=DMG Green",
        "lid_off_min=15",
    ] {
        assert!(text.lines().any(|l| l == line), "no {line} in {text:?}");
    }

    let old = tmp_root();
    std::fs::write(
        old.path().join("Config/omega-zero.state"),
        "cart=\nbrightness=5\nblue_light=0\nvolume=60\nmuted=0\nclock_set=1\nutc_offset_min=0\nlid_off_min=7\n",
    )
    .unwrap();
    let read = read_app_state(old.path());
    assert!(read.auto_load && read.eject_save && read.rewind && read.turbo);
    assert_eq!(
        read.lid_off_min, 3,
        "7 is not a choice Lid Power Off offers"
    );
    assert_eq!(read.gb_colors, omega_store::GbColors::Auto);
}

/// The file a card keeps is the one earlier versions wrote, key for key and in the same order,
/// with each setting added since at the end: an older omega-zero still reads it.
#[test]
fn the_state_file_keeps_its_keys_and_their_order() {
    let default: String = [
        "cart=\n",
        "cart_platform=\n",
        "brightness=5\n",
        "blue_light=0\n",
        "volume=60\n",
        "volume_hp=60\n",
        "muted=0\n",
        "muted_hp=0\n",
        "clock_set=0\n",
        "utc_offset_min=0\n",
        "rumble=1\n",
        "ff_speed=6\n",
        "ff_sound=0\n",
        "colour_correction=0\n",
        "screen_filter=lcd\n",
        "wifi=0\n",
        "ssh=on\n",
        "bluetooth=off\n",
        "backdrop=\n",
        "backdrop_moving=1\n",
        "backdrop_colour=night\n",
        "font=bold\n",
        "auto_load=1\n",
        "eject_save=1\n",
        "rewind=1\n",
        "turbo=1\n",
        "blending=off\n",
        "gb_palette=auto\n",
        "show_recents=0\n",
        "show_titles=0\n",
        "clock_24h=1\n",
        "lid_off_min=3\n",
        "cheevos=0\n",
        "cheevos_hardcore=0\n",
        "boot_animation=0\n",
        "holo=1\n",
        "borders=1\n",
        "run_ahead=0\n",
        "online_name=\n",
        "relay=1\n",
        "online_password=\n",
        "online_address=\n",
        "backup=0\n",
        "backup_host=\n",
        "backup_name=\n",
        "backup_user=\n",
        "backup_password=\n",
        "backup_share=\n",
        "backup_dir=\n",
        "shelf=\n",
        "picked=\n",
        "picked_platform=\n",
        "psp_screen=fit\n",
        "menu_sounds=1\n",
        "menu_music=1\n",
        "menu_sounds_volume=5\n",
        "menu_music_volume=5\n",
        "test_updates=0\n",
        "auto_backups=5\n",
        "shelf_by_play=0\n",
        "saves_by_play=0\n",
        "friends=1\n",
        "friends_online=1\n",
        "friends_game=1\n",
        "friend_toasts=1\n",
        "hint_ai=\n",
    ]
    .concat();
    assert_eq!(app_state_text(&AppState::default()), default);
    let s = AppState {
        cart: Some("Cheats = On".into()),
        cart_platform: Some(Platform::Gba),
        brightness: 3,
        blue_light: 9,
        volume: 71,
        volume_hp: 20,
        muted: true,
        clock_set: true,
        utc_offset_min: -450,
        ssh: false,
        bluetooth: true,
        online_name: "Matan".into(),
        backup_host: "1.2.3.4".into(),
        picked_platform: Some(Platform::Psp),
        ..AppState::default()
    };
    let sample: String = [
        "cart=Cheats = On\n",
        "cart_platform=gba\n",
        "brightness=3\n",
        "blue_light=9\n",
        "volume=71\n",
        "volume_hp=20\n",
        "muted=1\n",
        "muted_hp=0\n",
        "clock_set=1\n",
        "utc_offset_min=-450\n",
        "rumble=1\n",
        "ff_speed=6\n",
        "ff_sound=0\n",
        "colour_correction=0\n",
        "screen_filter=lcd\n",
        "wifi=0\n",
        "ssh=off\n",
        "bluetooth=on\n",
        "backdrop=\n",
        "backdrop_moving=1\n",
        "backdrop_colour=night\n",
        "font=bold\n",
        "auto_load=1\n",
        "eject_save=1\n",
        "rewind=1\n",
        "turbo=1\n",
        "blending=off\n",
        "gb_palette=auto\n",
        "show_recents=0\n",
        "show_titles=0\n",
        "clock_24h=1\n",
        "lid_off_min=3\n",
        "cheevos=0\n",
        "cheevos_hardcore=0\n",
        "boot_animation=0\n",
        "holo=1\n",
        "borders=1\n",
        "run_ahead=0\n",
        "online_name=Matan\n",
        "relay=1\n",
        "online_password=\n",
        "online_address=\n",
        "backup=0\n",
        "backup_host=1.2.3.4\n",
        "backup_name=\n",
        "backup_user=\n",
        "backup_password=\n",
        "backup_share=\n",
        "backup_dir=\n",
        "shelf=\n",
        "picked=\n",
        "picked_platform=psp\n",
        "psp_screen=fit\n",
        "menu_sounds=1\n",
        "menu_music=1\n",
        "menu_sounds_volume=5\n",
        "menu_music_volume=5\n",
        "test_updates=0\n",
        "auto_backups=5\n",
        "shelf_by_play=0\n",
        "saves_by_play=0\n",
        "friends=1\n",
        "friends_online=1\n",
        "friends_game=1\n",
        "friend_toasts=1\n",
        "hint_ai=\n",
    ]
    .concat();
    assert_eq!(app_state_text(&s), sample);
}

#[test]
fn every_setting_round_trips_through_the_file() {
    let d = tmp_root();
    let s = AppState {
        cart: Some("Emerald".into()),
        volume_hp: 15,
        muted_hp: true,
        ssh: false,
        backdrop: Some(BackdropStyle::Dotted),
        menu_sounds: false,
        menu_music: false,
        menu_sounds_volume: 10,
        menu_music_volume: 1,
        test_updates: true,
        auto_backups: 3,
        psp_screen: "stretch".into(),
        backup_password: "p a=ss".into(),
        ..AppState::default()
    };
    write_app_state(d.path(), &s).unwrap();
    assert_eq!(read_app_state(d.path()), s);
}

#[test]
fn a_file_from_before_the_menu_sounds_keeps_them_on() {
    let d = tmp_root();
    let old = app_state_text(&AppState::default()).replace(
        "menu_sounds=1\nmenu_music=1\nmenu_sounds_volume=5\nmenu_music_volume=5\n",
        "",
    );
    std::fs::write(d.path().join("Config/omega-zero.state"), old).unwrap();
    let s = read_app_state(d.path());
    assert!(s.menu_sounds && s.menu_music);
}
