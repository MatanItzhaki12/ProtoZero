use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

static SEQ: AtomicU64 = AtomicU64::new(0);

/// A paced write's slice, and the rest after each: the card takes a slice, and what a game
/// reads from it, as a PSP game reads its disc, goes between slices rather than waiting behind
/// the whole file.
const PACED_SLICE: usize = 512 * 1024;
const PACED_REST: Duration = Duration::from_millis(15);

/// `bytes` written beside `path` and renamed over it, so a reader finds the old file or the new
/// one whole, never a part of either.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    write_dated(path, bytes, None, false, false)
}

/// As [`atomic_write`], the file dated `modified` from the moment it is there to be read.
pub fn atomic_write_dated(path: &Path, bytes: &[u8], modified: SystemTime) -> std::io::Result<()> {
    write_dated(path, bytes, Some(modified), false, false)
}

/// As [`atomic_write`], put in place in steps that power lost cannot leave half done on FAT
/// (see [`replace`]): for a game's save and resume state, which are read through
/// [`read_replaced`].
pub fn replace_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    write_dated(path, bytes, None, false, true)
}

/// As [`replace_write`], a slice at a time, each on the card before the next: for a large file
/// that can wait, written while a game reads the same card. A PSP state is 40 MB, and written
/// whole it held the game's reads for seconds.
pub fn replace_write_paced(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    write_dated(path, bytes, None, true, true)
}

fn write_dated(
    path: &Path,
    bytes: &[u8],
    modified: Option<SystemTime>,
    paced: bool,
    stepwise: bool,
) -> std::io::Result<()> {
    let tmp = temp_path(path);
    let put = write_temp(&tmp, bytes, modified, paced).and_then(|()| {
        if stepwise {
            replace(&tmp, path)
        } else {
            std::fs::rename(&tmp, path).map(|()| sync_dir(path))
        }
    });
    if put.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    put
}

/// `tmp`, on the card whole, put in `path`'s place a step at a time, each step on the card before
/// the next. A rename over a file on FAT both frees the old file's clusters and points its
/// entry at the new ones, two writes the card may take in either order: power lost between
/// them left a resume state whose entry pointed at freed clusters, and reading it turned the
/// card read-only. Here the old file is first renamed aside, a rename that moves no cluster,
/// then the new one renamed in, and only then the old one removed, so the file at `path` is
/// always whole; power lost between the two renames leaves it aside, where [`read_replaced`]
/// finds it. A reader that does not look aside may find no file for a moment, so this is for
/// files only the game's own start reads.
fn replace(tmp: &Path, path: &Path) -> std::io::Result<()> {
    let aside = aside_path(path);
    // one left by power lost mid-replace: `path` is whole or `aside` is all there is
    if aside.exists() {
        if path.exists() {
            std::fs::remove_file(&aside)?;
        } else {
            std::fs::rename(&aside, path)?;
        }
        sync_dir(path);
    }
    let had = path.exists();
    if had {
        std::fs::rename(path, &aside)?;
        sync_dir(path);
    }
    if let Err(e) = std::fs::rename(tmp, path) {
        if had {
            let _ = std::fs::rename(&aside, path);
        }
        sync_dir(path);
        return Err(e);
    }
    sync_dir(path);
    if had {
        std::fs::remove_file(&aside)?;
        sync_dir(path);
    }
    Ok(())
}

/// The file at `path`, or, where power was lost as it was being replaced, the one set aside
/// for it.
pub fn read_replaced(path: &Path) -> std::io::Result<Vec<u8>> {
    match std::fs::read(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            std::fs::read(aside_path(path)).map_err(|_| e)
        }
        read => read,
    }
}

pub(crate) fn sync_dir(path: &Path) {
    if let Some(dir) = path.parent() {
        if let Ok(d) = File::open(dir) {
            let _ = d.sync_all();
        }
    }
}

fn write_temp(
    tmp: &Path,
    bytes: &[u8],
    modified: Option<SystemTime>,
    paced: bool,
) -> std::io::Result<()> {
    let mut f = File::create(tmp)?;
    if paced {
        for slice in bytes.chunks(PACED_SLICE) {
            f.write_all(slice)?;
            f.sync_data()?;
            std::thread::sleep(PACED_REST);
        }
    } else {
        f.write_all(bytes)?;
    }
    if let Some(time) = modified {
        f.set_modified(time)?;
    }
    f.sync_all()
}

const NAME_MAX: usize = 255;

fn temp_path(path: &Path) -> PathBuf {
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    hidden_beside(path, &format!(".{}.{seq}.tmp", std::process::id()))
}

/// Where a file being replaced is kept until the new one is in its place.
fn aside_path(path: &Path) -> PathBuf {
    hidden_beside(path, ".old")
}

/// A hidden name beside `path`, its own name cut short where it must be for `tail` to fit.
fn hidden_beside(path: &Path, tail: &str) -> PathBuf {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let mut room = NAME_MAX.saturating_sub(tail.len() + 1).min(name.len());
    while room > 0 && !name.is_char_boundary(room) {
        room -= 1;
    }
    let tmp = format!(".{}{tail}", &name[..room]);
    match path.parent() {
        Some(dir) => dir.join(tmp),
        None => PathBuf::from(tmp),
    }
}
