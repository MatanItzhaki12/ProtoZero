//! Where a file sent from the setup's page goes on the card, decided on the handheld by its name
//! alone, and what is checked of it: a name that could reach outside its folder or that the
//! card's FAT32 would not take is cleaned, a file too big for FAT32 or for the room left is
//! refused, and a BIOS or a `prod.keys` is checked once it has all arrived.
//!
//! Games go to their system's folder under Games: `.gba`, `.gb`, `.gbc`, `.sfc` and `.smc`, a
//! PlayStation game's `.cue`, `.bin` and `.m3u`, and a PSP game's `.iso` and `.cso`. A `.chd`
//! or a `.pbp` is either, so the page asks which. `gba_bios.bin`, a PlayStation BIOS
//! (`scph*.bin`) and `prod.keys` go to BIOS. An archive is refused, to be unzipped first, and so
//! is a Nintendo DS game.

use std::path::{Path, PathBuf};

use omega_store::Platform;

/// The largest file FAT32 holds: a byte under 4 GiB.
pub const FAT_MAX: u64 = 4 * 1024 * 1024 * 1024 - 1;

/// What a GBA BIOS and a PlayStation BIOS each weigh.
pub const GBA_BIOS_BYTES: u64 = 16 * 1024;
pub const PS1_BIOS_BYTES: u64 = 512 * 1024;

/// The most a `prod.keys` may weigh: a few hundred lines of keys.
const KEYS_MAX: u64 = 64 * 1024;

/// The room kept free on the card beyond what a file needs, for saves and states.
pub const RESERVE: u64 = 32 * 1024 * 1024;

/// The longest a name may be in bytes, leaving room in FAT32's 255 for the hidden `.part`
/// name it arrives under.
const NAME_MAX: usize = 240;

/// The GBA BIOS's CRC-32: the one Nintendo shipped in every GBA.
const GBA_BIOS_CRC: u32 = 0x8197_7335;

/// The CRC-32s of the PlayStation BIOSes the PlayStation core is known to run: SCPH-1000,
/// 1001, 5500, 5501, 5502, 7000, 7001, 7502 and 101.
const PS1_BIOS_CRCS: [u32; 9] = [
    0x3b60_1fc8,
    0x3715_7331,
    0xff3e_eb8c,
    0x8d8c_b7e4,
    0xd786_f0b9,
    0xec54_1cd0,
    0x5022_24b6,
    0x3181_78bf,
    0x171b_dcec,
];

/// What a file is, for where it goes and what is checked of it.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Game(Platform),
    GbaBios,
    Ps1Bios,
    /// A Switch's `prod.keys`, for Switch Local.
    Keys,
}

/// Where a file goes: a folder under the card's root and its cleaned name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dest {
    pub dir: String,
    pub name: String,
    pub kind: Kind,
}

impl Dest {
    /// Where it ends up.
    pub fn path(&self, root: &Path) -> PathBuf {
        root.join(&self.dir).join(&self.name)
    }

    /// Where it arrives: hidden beside where it ends up, so the shelf takes no half of it for a
    /// game, until the last piece renames it into place.
    pub fn part(&self, root: &Path) -> PathBuf {
        root.join(&self.dir).join(format!(".{}.part", self.name))
    }
}

/// A file turned away, and the HTTP status that says why.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub status: &'static str,
    pub why: &'static str,
}

const fn refused(status: &'static str, why: &'static str) -> Route {
    Route::Refused(Refusal { status, why })
}

const UNPROCESSABLE: &str = "422 Unprocessable Content";

/// Where a file goes, or why it does not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Route {
    To(Dest),
    /// A `.chd` or a `.pbp`: a PlayStation or a PSP game, as the player says.
    Ask,
    Refused(Refusal),
}

/// Where `name`, `size` bytes, goes; `disc` answers which system a `.chd` or a `.pbp` is for.
pub fn route(name: &str, size: u64, disc: Option<Platform>) -> Route {
    let Some(name) = clean_name(name) else {
        return refused(UNPROCESSABLE, "That file's name will not do: rename it");
    };
    if size == 0 {
        return refused(UNPROCESSABLE, "The file is empty");
    }
    if size > FAT_MAX {
        return refused(
            "413 Content Too Large",
            "4 GB or more: too big for the card's FAT32",
        );
    }
    let lower = name.to_ascii_lowercase();
    let ext = lower.rsplit_once('.').map_or("", |(_, e)| e);
    let to = |dir: &str, kind| {
        Route::To(Dest {
            dir: dir.to_string(),
            name: name.clone(),
            kind,
        })
    };
    let game = |platform: Platform| {
        to(
            &format!("Games/{}", platform.dir_name()),
            Kind::Game(platform),
        )
    };
    if lower == "gba_bios.bin" {
        return match size {
            GBA_BIOS_BYTES => to("BIOS", Kind::GbaBios),
            _ => refused(UNPROCESSABLE, "A GBA BIOS is 16 KB: this is not one"),
        };
    }
    if lower.starts_with("scph") && ext == "bin" {
        return match size {
            PS1_BIOS_BYTES => to("BIOS", Kind::Ps1Bios),
            _ => refused(
                UNPROCESSABLE,
                "A PlayStation BIOS is 512 KB: this is not one",
            ),
        };
    }
    if lower == "prod.keys" {
        return match size <= KEYS_MAX {
            true => to("BIOS", Kind::Keys),
            false => refused(UNPROCESSABLE, "Too big for a prod.keys"),
        };
    }
    match ext {
        "gba" => game(Platform::Gba),
        "gb" => game(Platform::Gb),
        "gbc" => game(Platform::Gbc),
        "sfc" | "smc" => game(Platform::Snes),
        "cue" | "bin" | "m3u" => game(Platform::Ps1),
        "iso" | "cso" => game(Platform::Psp),
        "chd" | "pbp" => match disc {
            Some(platform @ (Platform::Ps1 | Platform::Psp)) => game(platform),
            _ => Route::Ask,
        },
        "zip" | "7z" | "rar" | "gz" | "tar" => refused(
            UNPROCESSABLE,
            "An archive: unzip it first, then send what is inside",
        ),
        "nds" => refused(UNPROCESSABLE, "Proto-Zero does not play Nintendo DS games"),
        _ => refused(
            UNPROCESSABLE,
            "Not a game, a BIOS or a prod.keys Proto-Zero knows",
        ),
    }
}

/// The characters FAT32 will not keep in a name, and the slashes that would make it a path.
const FORBIDDEN: &[char] = &['<', '>', ':', '"', '/', '\\', '|', '?', '*'];

/// The names Windows keeps for its devices, which a card read on Windows chokes on.
const DEVICES: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// `raw` as a name safe on the card: its last part only, whatever path it came with, the
/// characters FAT32 refuses made underscores, no control characters, no dots or spaces at
/// either end (a leading dot would hide it, a trailing one FAT32 drops), a device's name made
/// another, and no longer than [`NAME_MAX`] bytes, its extension kept. None where nothing is
/// left.
pub fn clean_name(raw: &str) -> Option<String> {
    let last = raw.rsplit(['/', '\\']).next().unwrap_or("");
    let mapped: String = last
        .chars()
        .filter(|c| !c.is_control())
        .map(|c| if FORBIDDEN.contains(&c) { '_' } else { c })
        .collect();
    let mut name = mapped
        .trim_matches(|c: char| c == '.' || c.is_whitespace())
        .to_string();
    if name.is_empty() {
        return None;
    }
    let stem = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    if DEVICES.contains(&stem.as_str()) {
        name.insert(0, '_');
    }
    if name.len() > NAME_MAX {
        let (stem, ext) = match name.rsplit_once('.') {
            Some((s, e)) if e.len() <= 16 => (s.to_string(), format!(".{e}")),
            _ => (name.clone(), String::new()),
        };
        let mut cut = NAME_MAX - ext.len();
        while !stem.is_char_boundary(cut) {
            cut -= 1;
        }
        name = format!("{}{ext}", stem[..cut].trim_end());
    }
    Some(name)
}

/// Whether the card has room for `need` more bytes, with [`RESERVE`] to spare; where its room
/// cannot be told, it is taken to have it.
pub fn room(free: Option<u64>, need: u64) -> bool {
    free.is_none_or(|free| need.saturating_add(RESERVE) <= free)
}

/// What the card already has where a file would go.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum OnCard {
    Absent,
    /// A file of the same name and size: taken for the same file.
    Same,
    /// A file of the same name and another size, replaced only when the player says so.
    Differs(u64),
}

pub fn on_card(path: &Path, size: u64) -> OnCard {
    match std::fs::metadata(path) {
        Ok(meta) if meta.len() == size => OnCard::Same,
        Ok(meta) => OnCard::Differs(meta.len()),
        Err(_) => OnCard::Absent,
    }
}

/// A file of `kind` that has all arrived, `bytes` its whole for a BIOS or a `prod.keys` (a
/// game is not read): a warning to show where a BIOS is not one known, kept all the same, or
/// why it is not kept at all.
pub fn check_arrived(kind: Kind, bytes: &[u8]) -> Result<Option<&'static str>, &'static str> {
    match kind {
        Kind::Game(_) => Ok(None),
        Kind::GbaBios => Ok((crate::label_sync::crc32(bytes) != GBA_BIOS_CRC)
            .then_some("Not the GBA BIOS Proto-Zero knows: kept, but games may not start")),
        Kind::Ps1Bios => Ok((!PS1_BIOS_CRCS.contains(&crate::label_sync::crc32(bytes)))
            .then_some("Not a PlayStation BIOS Proto-Zero knows: kept, but games may not start")),
        Kind::Keys => {
            let text = std::str::from_utf8(bytes).map_err(|_| "Not a prod.keys: not text")?;
            omega_switch::keys::Keys::parse(text)
                .map(|_| None)
                .map_err(|_| "This prod.keys lacks the keys Switch Local needs")
        }
    }
}

/// Whether `kind` is read whole once it arrives, to be checked.
pub fn checked_whole(kind: Kind) -> bool {
    !matches!(kind, Kind::Game(_))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dest(name: &str, size: u64) -> Dest {
        match route(name, size, None) {
            Route::To(dest) => dest,
            other => panic!("{name}: {other:?}"),
        }
    }

    fn why(name: &str, size: u64) -> &'static str {
        match route(name, size, None) {
            Route::Refused(r) => r.why,
            other => panic!("{name} was not refused: {other:?}"),
        }
    }

    #[test]
    fn each_game_goes_to_its_systems_folder_by_its_extension() {
        for (name, dir) in [
            ("Emerald.gba", "Games/GBA"),
            ("Tetris.GB", "Games/GB"),
            ("Zelda DX.gbc", "Games/GBC"),
            ("Mario World.sfc", "Games/SNES"),
            ("Mario World.smc", "Games/SNES"),
            ("FF7 (Disc 1).cue", "Games/PS1"),
            ("FF7 (Disc 1).bin", "Games/PS1"),
            ("FF7.m3u", "Games/PS1"),
            ("Patapon.iso", "Games/PSP"),
            ("Patapon.cso", "Games/PSP"),
        ] {
            let d = dest(name, 1000);
            assert_eq!(d.dir, dir, "{name}");
            assert_eq!(d.name, name, "{name}");
        }
    }

    #[test]
    fn a_chd_or_a_pbp_is_asked_about_then_goes_where_the_player_said() {
        assert_eq!(route("Crash.chd", 5, None), Route::Ask);
        assert_eq!(route("Crash.PBP", 5, None), Route::Ask);
        assert_eq!(route("Crash.chd", 5, Some(Platform::Gba)), Route::Ask);
        match route("Crash.chd", 5, Some(Platform::Ps1)) {
            Route::To(d) => assert_eq!(d.dir, "Games/PS1"),
            other => panic!("{other:?}"),
        }
        match route("Lumines.pbp", 5, Some(Platform::Psp)) {
            Route::To(d) => assert_eq!(d.dir, "Games/PSP"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn archives_ds_games_and_strangers_are_refused() {
        assert!(why("games.zip", 10).contains("unzip it first"));
        assert!(why("games.7z", 10).contains("unzip it first"));
        assert!(why("Pokemon Platinum.nds", 10).contains("Nintendo DS"));
        assert!(why("notes.txt", 10).contains("Not a game"));
        assert!(why("noextension", 10).contains("Not a game"));
        assert!(why("empty.gba", 0).contains("empty"));
        match route("huge.iso", FAT_MAX + 1, None) {
            Route::Refused(r) => {
                assert!(r.status.starts_with("413"), "{r:?}");
                assert!(r.why.contains("FAT32"));
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(route("big.iso", FAT_MAX, None), Route::To(_)));
    }

    #[test]
    fn bios_files_and_keys_go_to_bios_by_name_and_size() {
        let d = dest("gba_bios.bin", GBA_BIOS_BYTES);
        assert_eq!((d.dir.as_str(), d.kind), ("BIOS", Kind::GbaBios));
        assert!(why("gba_bios.bin", 1000).contains("16 KB"));
        let d = dest("SCPH1001.BIN", PS1_BIOS_BYTES);
        assert_eq!((d.dir.as_str(), d.kind), ("BIOS", Kind::Ps1Bios));
        assert_eq!(d.name, "SCPH1001.BIN");
        assert!(why("scph5501.bin", 1000).contains("512 KB"));
        let d = dest("prod.keys", 4000);
        assert_eq!((d.dir.as_str(), d.kind), ("BIOS", Kind::Keys));
        assert!(why("prod.keys", 1 << 20).contains("prod.keys"));
    }

    #[test]
    fn names_are_cleaned_of_paths_and_what_fat32_refuses() {
        assert_eq!(clean_name("../../System/omega.gba").unwrap(), "omega.gba");
        assert_eq!(clean_name("..\\..\\BIOS\\x.gba").unwrap(), "x.gba");
        assert_eq!(
            clean_name("a<b>c:d\"e|f?g*h.gba").unwrap(),
            "a_b_c_d_e_f_g_h.gba"
        );
        assert_eq!(clean_name(".hidden.gba").unwrap(), "hidden.gba");
        assert_eq!(clean_name("  trailing.gba. ").unwrap(), "trailing.gba");
        assert_eq!(clean_name("tab\there\n.gba").unwrap(), "tabhere.gba");
        assert_eq!(clean_name("CON.gba").unwrap(), "_CON.gba");
        assert_eq!(clean_name("con .sfc").unwrap(), "_con .sfc");
        assert_eq!(
            clean_name("Pokémon Émeraude.gba").unwrap(),
            "Pokémon Émeraude.gba"
        );
        for nothing in ["", ".", "..", "/", "dir/", " . "] {
            assert_eq!(clean_name(nothing), None, "{nothing:?}");
        }
        let long = format!("{}.gba", "é".repeat(200));
        let cut = clean_name(&long).unwrap();
        assert!(cut.len() <= NAME_MAX, "{}", cut.len());
        assert!(cut.ends_with(".gba"), "{cut}");
        let d = dest("../Saves/evil.gba", 10);
        assert_eq!(
            d.path(Path::new("/card")),
            Path::new("/card/Games/GBA/evil.gba")
        );
        assert_eq!(
            d.part(Path::new("/card")),
            Path::new("/card/Games/GBA/.evil.gba.part")
        );
        assert!(omega_store::is_hidden(&d.part(Path::new("/card"))));
    }

    #[test]
    fn the_known_bios_passes_and_another_is_kept_with_a_warning() {
        assert_eq!(
            check_arrived(Kind::Game(Platform::Gba), b"anything"),
            Ok(None)
        );
        let odd = vec![0x18u8; GBA_BIOS_BYTES as usize];
        let warned = check_arrived(Kind::GbaBios, &odd).unwrap();
        assert!(warned.unwrap().contains("kept"), "{warned:?}");
        let warned = check_arrived(Kind::Ps1Bios, &[0u8; 16]).unwrap();
        assert!(warned.is_some());
        assert!(checked_whole(Kind::GbaBios) && checked_whole(Kind::Keys));
        assert!(!checked_whole(Kind::Game(Platform::Psp)));
    }

    #[test]
    fn prod_keys_must_hold_what_switch_local_needs() {
        assert!(check_arrived(Kind::Keys, b"not keys at all").is_err());
        assert!(check_arrived(Kind::Keys, &[0xff, 0xfe, 0x00]).is_err());
        let text = omega_switch::keys::NEEDED
            .iter()
            .map(|name| format!("{name} = {}", "0a".repeat(16)))
            .collect::<Vec<_>>()
            .join("\n");
        let checked = check_arrived(Kind::Keys, text.as_bytes());
        assert_eq!(checked, Ok(None), "{text}");
    }

    #[test]
    fn room_keeps_a_reserve_and_an_unknown_card_is_let_be() {
        assert!(room(None, u64::MAX));
        assert!(room(Some(RESERVE + 100), 100));
        assert!(!room(Some(RESERVE + 99), 100));
        assert!(!room(Some(10), 1));
    }

    #[test]
    fn the_card_is_asked_what_it_has_there() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("x.gba");
        assert_eq!(on_card(&path, 3), OnCard::Absent);
        std::fs::write(&path, b"abc").unwrap();
        assert_eq!(on_card(&path, 3), OnCard::Same);
        assert_eq!(on_card(&path, 4), OnCard::Differs(3));
    }
}
