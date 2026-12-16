//! A file sent from the setup's page, a piece at a time: the page asks where it goes first
//! (`begin`), then sends it in pieces of up to [`CHUNK_MAX`] (`put`), each written to the hidden
//! `.name.part` beside where it goes as it arrives. A piece sent from the wrong place, as after
//! the Wi-Fi dropped, is answered 409 with where the part really ends, and the page goes on from
//! there; the last piece renames the part into place, where the shelf finds it.

use std::collections::HashSet;
use std::fs::OpenOptions;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

use omega_store::Platform;

use super::route::{self, Dest, OnCard, Route};
use super::{Progress, Sending};
use crate::hint_phone::form_fields;
use crate::json::quote;
use crate::web_server::{Reply, Request};

/// The most one piece may carry.
pub const CHUNK_MAX: u64 = 8 * 1024 * 1024;

/// How much of a piece is written at a time.
const WRITE_AT: usize = 256 * 1024;

/// What a request to send a file says of it, from its query.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Asked {
    pub name: String,
    pub size: u64,
    /// The system a `.chd` or a `.pbp` is for.
    pub disc: Option<Platform>,
    /// A file of the same name already on the card is to be replaced.
    pub replace: bool,
    /// Where the piece starts.
    pub offset: u64,
}

impl Asked {
    pub fn of(query: &str) -> Asked {
        let mut asked = Asked::default();
        for (name, value) in form_fields(query.as_bytes()) {
            match name.as_str() {
                "name" => asked.name = value,
                "size" => asked.size = value.parse().unwrap_or(0),
                "disc" => {
                    asked.disc = match value.as_str() {
                        "ps1" => Some(Platform::Ps1),
                        "psp" => Some(Platform::Psp),
                        _ => None,
                    }
                }
                "replace" => asked.replace = value == "1",
                "offset" => asked.offset = value.parse().unwrap_or(u64::MAX),
                _ => {}
            }
        }
        asked
    }
}

/// The files being written, so two browsers never write one at once.
#[derive(Default)]
pub struct Writing(Mutex<HashSet<PathBuf>>);

/// One file being written, let go when dropped.
struct Held<'a> {
    writing: &'a Writing,
    path: PathBuf,
}

impl Writing {
    fn hold(&self, path: &Path) -> Option<Held<'_>> {
        let mut held = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        held.insert(path.to_path_buf()).then(|| Held {
            writing: self,
            path: path.to_path_buf(),
        })
    }
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        self.writing
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&self.path);
    }
}

/// Everything a piece needs of the page it was sent to.
pub struct Card<'a> {
    pub root: &'a Path,
    /// The room left on the card, in bytes, where it can be told.
    pub free: &'a (dyn Fn(&Path) -> Option<u64> + Send + Sync),
    pub writing: &'a Writing,
    pub progress: &'a Mutex<Progress>,
}

fn answer(status: &'static str, fields: &[(&str, String)]) -> Reply {
    let members: Vec<String> = fields
        .iter()
        .map(|(k, v)| format!("{}:{v}", quote(k)))
        .collect();
    Reply::json(status, format!("{{{}}}", members.join(",")))
}

fn refusal(status: &'static str, why: &str) -> Reply {
    answer(status, &[("state", quote("refused")), ("why", quote(why))])
}

fn full() -> Reply {
    refusal(
        "507 Insufficient Storage",
        "The card is full: make room, or copy big games with a card reader",
    )
}

/// The length of the part written so far: none written is 0.
fn part_len(path: &Path) -> u64 {
    std::fs::metadata(path).map_or(0, |m| m.len())
}

/// Where the file asked about goes: `ready` with where its part ends, so a file half sent
/// before goes on from there; `same` for one the card has already; `differs` for another file
/// of its name, to replace only when asked to; `ask` for a `.chd` or `.pbp`; or refused, as
/// for want of room.
pub fn begin(card: &Card<'_>, asked: &Asked) -> Reply {
    let dest = match route::route(&asked.name, asked.size, asked.disc) {
        Route::To(dest) => dest,
        Route::Ask => return answer("200 OK", &[("state", quote("ask"))]),
        Route::Refused(r) => return refusal(r.status, r.why),
    };
    let path = dest.path(card.root);
    match route::on_card(&path, asked.size) {
        OnCard::Same if !asked.replace => {
            return answer("200 OK", &[("state", quote("same"))]);
        }
        OnCard::Differs(size) if !asked.replace => {
            return answer(
                "200 OK",
                &[("state", quote("differs")), ("size", size.to_string())],
            );
        }
        _ => {}
    }
    let part = dest.part(card.root);
    let mut offset = part_len(&part);
    if offset > asked.size {
        let _ = std::fs::remove_file(&part);
        offset = 0;
    }
    if !route::room((card.free)(card.root), asked.size - offset) {
        return full();
    }
    note(card, &dest, offset, asked.size, false);
    answer(
        "200 OK",
        &[
            ("state", quote("ready")),
            ("offset", offset.to_string()),
            ("to", quote(&dest.dir)),
            ("name", quote(&dest.name)),
        ],
    )
}

/// What the handheld shows of the file: how far it has come.
fn note(card: &Card<'_>, dest: &Dest, got: u64, size: u64, arrived: bool) {
    let mut progress = card
        .progress
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if arrived {
        progress.arrived += 1;
    }
    progress.sending = Some(Sending {
        name: dest.name.clone(),
        got,
        size,
        at: Instant::now(),
    });
}

/// One piece of a file, written where its part ends; the last renames it into place.
pub fn put(card: &Card<'_>, asked: &Asked, request: &mut Request<'_>) -> Reply {
    let dest = match route::route(&asked.name, asked.size, asked.disc) {
        Route::To(dest) => dest,
        Route::Ask => return refusal("422 Unprocessable Content", "Say which system it is for"),
        Route::Refused(r) => return refusal(r.status, r.why),
    };
    if request.length > CHUNK_MAX {
        return refusal("413 Content Too Large", "A piece is 8 MB at most");
    }
    let part = dest.part(card.root);
    let Some(_held) = card.writing.hold(&part) else {
        return answer("409 Conflict", &[("offset", part_len(&part).to_string())]);
    };
    let at = part_len(&part);
    if at != asked.offset {
        return answer("409 Conflict", &[("offset", at.to_string())]);
    }
    if asked.offset.saturating_add(request.length) > asked.size {
        return refusal("400 Bad Request", "That piece runs past the file's end");
    }
    match write_piece(card, &dest, asked, &part, request) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::StorageFull => return full(),
        Err(e) => {
            crate::log!("setup page: {}: {e}", dest.name);
            return answer(
                "400 Bad Request",
                &[
                    ("offset", part_len(&part).to_string()),
                    ("why", quote("The piece broke off: sending it again")),
                ],
            );
        }
    }
    let got = part_len(&part);
    if got < asked.size {
        return answer("200 OK", &[("offset", got.to_string())]);
    }
    match arrive(card, &dest, &part, asked.size) {
        Ok(warning) => {
            let mut fields = vec![("offset", got.to_string()), ("done", "true".to_string())];
            if let Some(warning) = warning {
                fields.push(("warn", quote(warning)));
            }
            answer("200 OK", &fields)
        }
        Err(why) => refusal("422 Unprocessable Content", why),
    }
}

/// The piece's bytes, written to the part as they come, the handheld told how far it is.
fn write_piece(
    card: &Card<'_>,
    dest: &Dest,
    asked: &Asked,
    part: &Path,
    request: &mut Request<'_>,
) -> io::Result<()> {
    if let Some(dir) = part.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut file = OpenOptions::new().create(true).append(true).open(part)?;
    let mut buf = vec![0u8; WRITE_AT];
    let mut got = asked.offset;
    loop {
        let n = match request.body.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => {
                file.flush()?;
                return Err(e);
            }
        };
        file.write_all(&buf[..n])?;
        got += n as u64;
        note(card, dest, got, asked.size, false);
    }
    file.flush()
}

/// The whole file arrived: a BIOS or a `prod.keys` checked, then the part renamed into place.
/// A warning where a BIOS is not one known; why, where the file is not kept.
fn arrive(
    card: &Card<'_>,
    dest: &Dest,
    part: &Path,
    size: u64,
) -> Result<Option<&'static str>, &'static str> {
    let file = std::fs::File::open(part).map_err(|_| "The file could not be read back")?;
    file.sync_all()
        .map_err(|_| "The file could not be written")?;
    drop(file);
    let warning = match route::checked_whole(dest.kind) {
        true => {
            let bytes = std::fs::read(part).map_err(|_| "The file could not be read back")?;
            match route::check_arrived(dest.kind, &bytes) {
                Ok(warning) => warning,
                Err(why) => {
                    let _ = std::fs::remove_file(part);
                    return Err(why);
                }
            }
        }
        false => None,
    };
    std::fs::rename(part, dest.path(card.root))
        .map_err(|_| "The file could not be put in place")?;
    note(card, dest, size, size, true);
    Ok(warning)
}
