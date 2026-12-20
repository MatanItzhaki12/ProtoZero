//! SHA-256 in lower-case hex, a file summed a piece at a time so it is never held whole.

use std::fmt::Write as _;
use std::io::Read;
use std::path::Path;

use sha2::{Digest, Sha256};

fn finish(s: Sha256) -> String {
    s.finalize()
        .iter()
        .fold(String::with_capacity(64), |mut out, b| {
            let _ = write!(out, "{b:02x}");
            out
        })
}

/// `bytes`' SHA-256, in lower-case hex.
pub fn hex(bytes: &[u8]) -> String {
    finish(Sha256::new_with_prefix(bytes))
}

/// The SHA-256 of the file at `path`, read a piece at a time.
pub fn file(path: &Path) -> std::io::Result<String> {
    let mut f = std::fs::File::open(path)?;
    let mut s = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            return Ok(finish(s));
        }
        s.update(&buf[..n]);
    }
}
