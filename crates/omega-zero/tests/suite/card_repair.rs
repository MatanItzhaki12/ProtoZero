//! The card repaired once the kernel has turned it read-only: on the shelf at once, and in a
//! game, with a toast, once the game is put away.

use crate::common;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use omega_input::Action;
use omega_ui::Toast;
use omega_zero::app::{App, Phase};
use omega_zero::card_repair::Mount;

type Repairs = Arc<Mutex<Vec<(PathBuf, Mount)>>>;

/// `a` watching a card that the mounts list as `options`, with the repair it starts noted.
fn watched(a: &mut App, root: &Path, options: &str) -> Repairs {
    std::fs::create_dir_all(root.join("System")).unwrap();
    std::fs::write(root.join("System/card_repair.sh"), b"exit 0").unwrap();
    let mounts = root.join("mounts");
    std::fs::write(
        &mounts,
        format!("/dev/mmcblk0p7 {} vfat {options} 0 0\n", root.display()),
    )
    .unwrap();
    let repairs: Repairs = Arc::default();
    let noted = repairs.clone();
    a.use_card_repair(mounts, move |script, mount| {
        noted
            .lock()
            .unwrap()
            .push((script.to_path_buf(), mount.clone()));
        Ok(())
    });
    repairs
}

fn run(a: &mut App, secs: f32) {
    for _ in 0..(secs * 60.0) as usize {
        a.update(1.0 / 60.0);
    }
}

#[test]
fn a_read_only_card_on_the_shelf_is_repaired() {
    let d = common::tmp_root_with_carts(&["Emerald", "Fusion"]);
    let mut a = common::boot(d.path());
    let repairs = watched(&mut a, d.path(), "ro,noatime,errors=remount-ro");
    run(&mut a, 6.0);

    let repairs = repairs.lock().unwrap();
    assert_eq!(repairs.len(), 1, "the repair ran {} times", repairs.len());
    let (script, mount) = &repairs[0];
    assert_eq!(script, &d.path().join("System/card_repair.sh"));
    assert_eq!(mount.device, "/dev/mmcblk0p7");
    assert_eq!(mount.fs, "vfat");
    assert!(a.card_repair_started());
}

#[test]
fn a_writable_card_is_left_alone() {
    let d = common::tmp_root_with_carts(&["Emerald", "Fusion"]);
    let mut a = common::boot(d.path());
    let repairs = watched(&mut a, d.path(), "rw,noatime,errors=remount-ro");
    run(&mut a, 12.0);
    assert!(
        repairs.lock().unwrap().is_empty(),
        "a writable card was repaired"
    );
}

#[test]
fn a_card_turned_read_only_in_a_game_is_told_and_repaired_once_the_game_is_put_away() {
    let d = common::tmp_root_with_carts(&["Emerald", "Fusion"]);
    let mut a = common::app_playing_in(d.path(), "Emerald");
    let repairs = watched(&mut a, d.path(), "ro,noatime");
    run(&mut a, 1.0);
    assert_eq!(
        a.toast(),
        Some(Toast::Saves("Card error: put the game away to repair it"))
    );
    run(&mut a, 6.0);
    assert!(
        repairs.lock().unwrap().is_empty(),
        "the repair closed a game being played"
    );

    a.apply(Action::Eject);
    run(&mut a, 8.0);
    assert!(
        matches!(a.phase(), Phase::Shelf),
        "the game was not put away"
    );
    assert_eq!(
        repairs.lock().unwrap().len(),
        1,
        "the card was not repaired"
    );
}
