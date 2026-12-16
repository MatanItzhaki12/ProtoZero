//! The setup's page served on 127.0.0.1, asked as a browser asks it.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::*;
use crate::web_server::tests::{ask, gone};

/// Services that take one user and password, and say no to anything else.
struct Fake;

impl Checks for Fake {
    fn cheevos(&self, user: &str, password: &str) -> Result<(String, String), String> {
        match (user, password) {
            ("matan", "secret pass") => Ok(("Matan".into(), "tok123".into())),
            _ => Err("Invalid User/Password combination.".into()),
        }
    }

    fn scraper(&self, account: &Account) -> Result<(), String> {
        match account.password.as_str() {
            "ss-pass" => Ok(()),
            _ => Err("ScreenScraper refused that user name or password".into()),
        }
    }

    fn has_scraper(&self) -> bool {
        true
    }
}

struct Rig {
    d: tempfile::TempDir,
    web: SetupWeb,
    cookie: String,
}

impl Rig {
    fn new() -> Rig {
        Rig::with(false, None)
    }

    fn with(open_wifi: bool, free: Option<u64>) -> Rig {
        let d = tempfile::tempdir().unwrap();
        crate::root::ensure(d.path());
        let web = SetupWeb::open(
            "127.0.0.1".parse().unwrap(),
            Options {
                root: d.path().to_path_buf(),
                open_wifi,
                checks: Arc::new(Fake),
                free: Arc::new(move |_: &Path| free),
            },
        )
        .unwrap();
        let first = ask("GET", web.url(), "", b"");
        assert!(first.starts_with("HTTP/1.1 200"), "{first}");
        let cookie = first
            .lines()
            .find_map(|l| l.strip_prefix("Set-Cookie: "))
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_string();
        Rig { d, web, cookie }
    }

    fn ask(&self, method: &str, path: &str, body: &[u8]) -> (u16, String) {
        let answer = ask(
            method,
            &format!("{}{path}", self.web.url()),
            &format!("Cookie: {}\r\n", self.cookie),
            body,
        );
        let status = answer[9..12].parse().unwrap();
        let body = answer.split("\r\n\r\n").nth(1).unwrap_or("").to_string();
        (status, body)
    }

    fn host(&self) -> String {
        self.web
            .url()
            .strip_prefix("http://")
            .unwrap()
            .split('/')
            .next()
            .unwrap()
            .to_string()
    }

    /// The page's path on the handheld, its token and all.
    fn path(&self, rest: &str) -> String {
        let rest_of = self.web.url().strip_prefix("http://").unwrap();
        format!("{}{rest}", &rest_of[rest_of.find('/').unwrap()..])
    }

    /// Sends `bytes` as `name` the way the page does: asked about, then in pieces of `piece`.
    fn send(&self, name: &str, bytes: &[u8], piece: usize) -> String {
        let q = format!("name={name}&size={}", bytes.len());
        let (status, begun) = self.ask("POST", &format!("begin?{q}"), b"");
        assert_eq!(status, 200, "{begun}");
        assert!(begun.contains("\"state\":\"ready\""), "{begun}");
        let mut off = offset_in(&begun);
        loop {
            let end = (off + piece).min(bytes.len());
            let (status, said) =
                self.ask("PUT", &format!("put?{q}&offset={off}"), &bytes[off..end]);
            assert_eq!(status, 200, "{said}");
            off = offset_in(&said);
            if off >= bytes.len() {
                return said;
            }
        }
    }
}

fn offset_in(json: &str) -> usize {
    let at = json.find("\"offset\":").unwrap() + "\"offset\":".len();
    json[at..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap()
}

fn game(n: usize) -> Vec<u8> {
    (0..n).map(|i| (i * 7 % 251) as u8).collect()
}

#[test]
fn the_page_and_its_status_answer_the_paired_browser() {
    let r = Rig::new();
    let (status, html) = r.ask("GET", "", b"");
    assert_eq!(status, 200);
    assert!(html.contains("Proto-Zero setup"));
    let (status, json) = r.ask("GET", "status", b"");
    assert_eq!(status, 200, "{json}");
    assert!(json.contains("\"arrived\":0"), "{json}");
    // another browser, unpaired, waits for Y
    let other = ask("GET", &format!("{}status", r.web.url()), "", b"");
    assert!(other.starts_with("HTTP/1.1 403"), "{other}");
    assert!(r.web.knocking());
}

#[test]
fn a_game_sent_in_pieces_arrives_whole_and_hidden_until_the_last() {
    let r = Rig::new();
    let bytes = game(100_000);
    let q = format!("name=Emerald.gba&size={}", bytes.len());
    let (_, begun) = r.ask("POST", &format!("begin?{q}"), b"");
    assert!(begun.contains("\"to\":\"Games/GBA\""), "{begun}");
    let (status, said) = r.ask("PUT", &format!("put?{q}&offset=0"), &bytes[..60_000]);
    assert_eq!(status, 200, "{said}");
    assert_eq!(offset_in(&said), 60_000);
    let dir = r.d.path().join("Games/GBA");
    assert!(
        !dir.join("Emerald.gba").exists(),
        "the half of it shows on the shelf"
    );
    assert!(dir.join(".Emerald.gba.part").exists());
    assert!(omega_store::scan(r.d.path()).unwrap().is_empty());
    let progress = r.web.progress();
    assert!(progress.uploading(), "{progress:?}");
    let (status, said) = r.ask("PUT", &format!("put?{q}&offset=60000"), &bytes[60_000..]);
    assert_eq!(status, 200, "{said}");
    assert!(said.contains("\"done\":true"), "{said}");
    assert_eq!(std::fs::read(dir.join("Emerald.gba")).unwrap(), bytes);
    assert!(!dir.join(".Emerald.gba.part").exists());
    let progress = r.web.progress();
    assert_eq!(progress.arrived, 1);
    assert!(!progress.uploading());
    // the same again is already there
    let (_, again) = r.ask("POST", &format!("begin?{q}"), b"");
    assert!(again.contains("\"state\":\"same\""), "{again}");
}

#[test]
fn a_piece_from_the_wrong_place_is_told_where_the_file_is() {
    let r = Rig::new();
    let bytes = game(5000);
    let q = format!("name=Tetris.gb&size={}", bytes.len());
    r.ask("POST", &format!("begin?{q}"), b"");
    r.ask("PUT", &format!("put?{q}&offset=0"), &bytes[..2000]);
    let (status, said) = r.ask("PUT", &format!("put?{q}&offset=4000"), &bytes[4000..]);
    assert_eq!(status, 409, "{said}");
    assert_eq!(offset_in(&said), 2000);
}

#[test]
fn a_dropped_upload_goes_on_from_where_the_card_has_it() {
    let r = Rig::new();
    let bytes = game(300_000);
    let q = format!("name=Zelda.gbc&size={}", bytes.len());
    r.ask("POST", &format!("begin?{q}"), b"");
    // the Wi-Fi drops 100 KB into a piece of 300
    {
        let mut s = TcpStream::connect(r.host()).unwrap();
        write!(
            s,
            "PUT {} HTTP/1.1\r\nHost: {}\r\nCookie: {}\r\nContent-Length: {}\r\n\r\n",
            r.path(&format!("put?{q}&offset=0")),
            r.host(),
            r.cookie,
            bytes.len()
        )
        .unwrap();
        s.write_all(&bytes[..100_000]).unwrap();
        s.flush().unwrap();
        std::thread::sleep(Duration::from_millis(200));
    }
    let part = r.d.path().join("Games/GBC/.Zelda.gbc.part");
    let until = Instant::now() + Duration::from_secs(5);
    while std::fs::metadata(&part).map_or(0, |m| m.len()) < 100_000 && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    // the piece's own answer is written once it finds the browser gone
    std::thread::sleep(Duration::from_millis(200));
    let (_, begun) = r.ask("POST", &format!("begin?{q}"), b"");
    let off = offset_in(&begun);
    assert_eq!(off, 100_000, "{begun}");
    let (status, said) = r.ask("PUT", &format!("put?{q}&offset={off}"), &bytes[off..]);
    assert_eq!(status, 200, "{said}");
    assert!(said.contains("\"done\":true"), "{said}");
    assert_eq!(
        std::fs::read(r.d.path().join("Games/GBC/Zelda.gbc")).unwrap(),
        bytes
    );
}

#[test]
fn a_full_card_is_507() {
    let r = Rig::with(false, Some(route::RESERVE + 1000));
    let (status, said) = r.ask("POST", "begin?name=Big.iso&size=5000", b"");
    assert_eq!(status, 507, "{said}");
    assert!(said.contains("card reader"), "{said}");
    let (status, _) = r.ask("POST", "begin?name=Small.gba&size=900", b"");
    assert_eq!(status, 200);
}

#[test]
fn status_answers_while_a_file_is_on_its_way() {
    let r = Rig::new();
    let bytes = game(50_000);
    let q = format!("name=Slow.sfc&size={}", bytes.len());
    r.ask("POST", &format!("begin?{q}"), b"");
    let mut s = TcpStream::connect(r.host()).unwrap();
    write!(
        s,
        "PUT {} HTTP/1.1\r\nHost: {}\r\nCookie: {}\r\nContent-Length: {}\r\n\r\n",
        r.path(&format!("put?{q}&offset=0")),
        r.host(),
        r.cookie,
        bytes.len()
    )
    .unwrap();
    s.write_all(&bytes[..10_000]).unwrap();
    s.flush().unwrap();
    std::thread::sleep(Duration::from_millis(100));
    let (status, json) = r.ask("GET", "status", b"");
    assert_eq!(status, 200, "{json}");
    assert!(json.contains("\"name\":\"Slow.sfc\""), "{json}");
    s.write_all(&bytes[10_000..]).unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    assert!(out.contains("\"done\":true"), "{out}");
}

#[test]
fn another_file_of_the_name_is_replaced_only_when_asked() {
    let r = Rig::new();
    r.send("Fusion.gba", &game(3000), 3000);
    let other = game(4000);
    let (_, said) = r.ask("POST", "begin?name=Fusion.gba&size=4000", b"");
    assert!(said.contains("\"state\":\"differs\""), "{said}");
    assert!(said.contains("\"size\":3000"), "{said}");
    let (_, said) = r.ask("POST", "begin?name=Fusion.gba&size=4000&replace=1", b"");
    assert!(said.contains("\"state\":\"ready\""), "{said}");
    let (status, said) = r.ask(
        "PUT",
        "put?name=Fusion.gba&size=4000&replace=1&offset=0",
        &other,
    );
    assert_eq!(status, 200, "{said}");
    assert_eq!(
        std::fs::read(r.d.path().join("Games/GBA/Fusion.gba")).unwrap(),
        other
    );
}

#[test]
fn bios_files_and_keys_are_checked_once_they_arrive() {
    let r = Rig::new();
    let said = r.send("gba_bios.bin", &[0x18; 16384], 16384);
    assert!(said.contains("\"warn\":"), "{said}");
    assert!(
        r.d.path().join("BIOS/gba_bios.bin").exists(),
        "a strange BIOS was not kept"
    );
    let (_, said) = r.ask("POST", "begin?name=gba_bios.bin&size=100", b"");
    assert!(said.contains("16 KB"), "{said}");
    let (status, said) = r.ask("PUT", "put?name=prod.keys&size=8&offset=0", b"not keys");
    assert_eq!(status, 422, "{said}");
    assert!(!r.d.path().join("BIOS/prod.keys").exists());
    assert!(!r.d.path().join("BIOS/.prod.keys.part").exists());
}

#[test]
fn a_disc_is_asked_about_and_archives_and_ds_games_refused() {
    let r = Rig::new();
    let (_, said) = r.ask("POST", "begin?name=Crash.chd&size=10", b"");
    assert!(said.contains("\"state\":\"ask\""), "{said}");
    let (_, said) = r.ask("POST", "begin?name=Crash.chd&size=10&disc=ps1", b"");
    assert!(said.contains("Games/PS1"), "{said}");
    let (status, said) = r.ask("POST", "begin?name=roms.zip&size=10", b"");
    assert_eq!(status, 422, "{said}");
    assert!(said.contains("unzip"), "{said}");
    let (status, _) = r.ask("POST", "begin?name=Platinum.nds&size=10", b"");
    assert_eq!(status, 422);
    let (_, said) = r.ask(
        "POST",
        "begin?name=..%2F..%2FSystem%2Fevil.gba&size=10",
        b"",
    );
    assert!(said.contains("\"name\":\"evil.gba\""), "{said}");
    assert!(said.contains("\"to\":\"Games/GBA\""), "{said}");
}

#[test]
fn a_sign_in_is_checked_before_it_is_kept_and_no_password_comes_back() {
    let r = Rig::new();
    let (status, said) = r.ask("POST", "cheevos", b"user=matan&password=wrong");
    assert_eq!(status, 422, "{said}");
    assert!(!r.d.path().join("Config/retroachievements.ini").exists());
    let (status, said) = r.ask("POST", "cheevos", b"user=matan&password=secret+pass");
    assert_eq!(status, 200, "{said}");
    assert!(!said.contains("secret"), "{said}");
    let kept = std::fs::read_to_string(r.d.path().join("Config/retroachievements.ini")).unwrap();
    assert!(kept.contains("token = tok123"), "{kept}");
    assert!(!kept.contains("secret"), "the password was written: {kept}");
    assert_eq!(r.web.take(), [WebEvent::Cheevos("Matan".into())]);
    let (status, said) = r.ask("POST", "scraper", b"user=ss&password=ss-pass");
    assert_eq!(status, 200, "{said}");
    assert!(!said.contains("ss-pass"), "{said}");
    let account = crate::label_sync::Account::load(r.d.path()).unwrap();
    assert_eq!(account.user, "ss");
    let (status, said) = r.ask("POST", "aikey", b"provider=gemini&key=AIza-1&model=");
    assert_eq!(status, 200, "{said}");
    assert!(!said.contains("AIza"), "{said}");
    assert_eq!(
        crate::hint_ai::keyed(r.d.path(), Provider::Gemini).key,
        "AIza-1"
    );
}

#[test]
fn an_open_wifi_takes_no_sign_in() {
    let r = Rig::with(true, None);
    let (status, said) = r.ask("POST", "cheevos", b"user=matan&password=secret+pass");
    assert_eq!(status, 403, "{said}");
    assert!(!r.d.path().join("Config/retroachievements.ini").exists());
    let (_, html) = r.ask("GET", "", b"");
    assert!(!html.contains("type=\"password\""));
}

#[test]
fn im_done_is_told_to_the_handheld() {
    let r = Rig::new();
    let (status, _) = r.ask("POST", "done", b"");
    assert_eq!(status, 200);
    assert_eq!(r.web.take(), [WebEvent::Done]);
}

#[test]
fn the_page_stops_when_dropped() {
    let r = Rig::new();
    let host = r.host();
    drop(r.web);
    assert!(gone(&host), "the page still answers at {host}");
}
