//! The card put right when the kernel has turned it read-only, as it does the moment it reads a
//! damaged FAT: nothing can be saved until it is checked. With no game in, where none is left to
//! lose, `System/card_repair.sh` is run, which unmounts the card, checks it with fsck.fat, says
//! each step on the screen and restarts the handheld. In a game a toast says once that it is
//! repaired as the game is put away.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use omega_ui::{Millis, Toast};

use crate::app::{App, Phase};

/// How often the mount is looked at.
const EVERY_MS: Millis = 5_000;
/// The card's repair, from its `System` directory.
const REPAIR: &str = "System/card_repair.sh";

/// What the repair is given: the card's device, where it is mounted and its filesystem.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mount {
    pub device: String,
    pub dir: String,
    pub fs: String,
}

/// Runs the repair on `script`, a copy off the card, for `mount`.
type Repairer = dyn Fn(&Path, &Mount) -> std::io::Result<()> + Send + Sync;

pub(crate) struct CardRepair {
    mounts: PathBuf,
    next: Millis,
    told: bool,
    started: bool,
    repairer: Arc<Repairer>,
}

impl Default for CardRepair {
    fn default() -> Self {
        CardRepair {
            mounts: PathBuf::from("/proc/mounts"),
            next: 0,
            told: false,
            started: false,
            repairer: Arc::new(run_repair),
        }
    }
}

/// `root`'s own mount in `mounts`, as /proc/mounts lists them, where it is read-only; none for
/// a writable card, or a root that is not a mount of its own, as a test's directory is not.
pub fn read_only_mount(mounts: &str, root: &Path) -> Option<Mount> {
    let root = root.to_str()?.trim_end_matches('/');
    mounts.lines().rev().find_map(|line| {
        let mut fields = line.split_whitespace();
        let (device, dir, fs, options) = (
            fields.next()?,
            fields.next()?,
            fields.next()?,
            fields.next()?,
        );
        if dir != root {
            return None;
        }
        options.split(',').any(|o| o == "ro").then(|| Mount {
            device: device.to_string(),
            dir: dir.to_string(),
            fs: fs.to_string(),
        })
    })
}

/// The repair started apart from omega-zero, which it closes as it unmounts the card: run from
/// a copy in /tmp, for the shell reading it off the card would be closed with it.
fn run_repair(script: &Path, mount: &Mount) -> std::io::Result<()> {
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};

    let copy = Path::new("/tmp/omega-card-repair.sh");
    std::fs::copy(script, copy)?;
    Command::new("sh")
        .arg(copy)
        .args([&mount.device, &mount.dir, &mount.fs])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .map(drop)
}

impl App {
    /// Reads `mounts` in place of /proc/mounts and hands the repair to `repairer`: for tests.
    pub fn use_card_repair(
        &mut self,
        mounts: PathBuf,
        repairer: impl Fn(&Path, &Mount) -> std::io::Result<()> + Send + Sync + 'static,
    ) {
        self.card = CardRepair {
            mounts,
            repairer: Arc::new(repairer),
            ..CardRepair::default()
        };
    }

    pub(crate) fn tick_card(&mut self, now: Millis) {
        if self.card.started || now < self.card.next {
            return;
        }
        self.card.next = now + EVERY_MS;
        let Some(root) = self.root.clone() else {
            return;
        };
        let Ok(mounts) = std::fs::read_to_string(&self.card.mounts) else {
            return;
        };
        let Some(mount) = read_only_mount(&mounts, &root) else {
            self.card.told = false;
            return;
        };
        let script = root.join(REPAIR);
        if !script.is_file() {
            return;
        }
        let in_game = matches!(
            self.phase,
            Phase::Inserting { .. }
                | Phase::Playing { .. }
                | Phase::Ejecting { .. }
                | Phase::Polaroids { .. }
                | Phase::Doze { cart: Some(_) }
        );
        if in_game {
            if !self.card.told {
                self.card.told = true;
                crate::log!("card: {} turned read-only in a game", mount.device);
                self.hud.toast(
                    Toast::Saves("Card error: put the game away to repair it"),
                    now,
                );
            }
            return;
        }
        crate::log!(
            "card: {} on {} is read-only, repairing it",
            mount.device,
            mount.dir
        );
        self.card.started = true;
        if let Err(e) = (self.card.repairer)(&script, &mount) {
            crate::log!("card: the repair did not start: {e}");
        }
    }

    /// Whether the card's repair has been started, which restarts the handheld.
    pub fn card_repair_started(&self) -> bool {
        self.card.started
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOUNTS: &str = "/dev/root / ext4 rw,relatime 0 0\n\
        /dev/mmcblk0p7 /mnt/sdcard vfat ro,noatime,fmask=0022,errors=remount-ro 0 0\n";

    #[test]
    fn a_read_only_card_is_found_by_its_mount() {
        assert_eq!(
            read_only_mount(MOUNTS, Path::new("/mnt/sdcard/")),
            Some(Mount {
                device: "/dev/mmcblk0p7".into(),
                dir: "/mnt/sdcard".into(),
                fs: "vfat".into(),
            })
        );
    }

    #[test]
    fn a_writable_card_or_another_directory_is_left_alone() {
        let rw = MOUNTS.replace("vfat ro,", "vfat rw,");
        assert_eq!(read_only_mount(&rw, Path::new("/mnt/sdcard")), None);
        assert_eq!(read_only_mount(MOUNTS, Path::new("/tmp/card")), None);
    }
}
