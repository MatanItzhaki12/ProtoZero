//! Ask on Phone's page, served from the handheld on the Wi-Fi while the QR code is up: the
//! screenshot of the game, the question, and a button for each chat app that copies the question
//! and opens the app, where the player pastes it and attaches the picture. A QR code carries only
//! text, and no chat app's link takes a picture, so the phone fetches them from the handheld.
//!
//! The page is at a path no one could guess, on a port the system picks, and answers only while
//! the QR code is up (or for [`OPEN_FOR`] at most): leaving the page stops it. [`PhonePage::serve`]
//! serves any such page; Settings' API key page (hint_key_page.rs) is one too.

use std::fmt::Write as _;
use std::io::{self, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::hint::{Chat, Hint};

/// How long the page answers at most, should the menu be left open.
pub const OPEN_FOR: Duration = Duration::from_secs(15 * 60);

/// How often the server looks for a phone, and for being told to stop.
const POLL: Duration = Duration::from_millis(50);

/// The handheld's address on the network it is joined to: none without one. Nothing is sent:
/// a UDP socket only asks the system which of its addresses leads out.
pub fn lan_address() -> Option<IpAddr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("1.1.1.1:53").ok()?;
    let ip = socket.local_addr().ok()?.ip();
    match ip {
        IpAddr::V4(v4) if v4.is_private() || v4.is_link_local() => Some(ip),
        _ => None,
    }
}

/// A page while it is served; dropping it stops the server.
pub struct PhonePage {
    url: String,
    stop: Arc<AtomicBool>,
}

/// A request to a page, its path from the page's own address (`/` for the page itself).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub post: bool,
    pub path: String,
    pub body: Vec<u8>,
}

/// What a page answers.
pub struct Reply {
    pub status: &'static str,
    pub kind: &'static str,
    pub body: Vec<u8>,
}

impl Reply {
    pub fn html(body: String) -> Reply {
        Reply {
            status: "200 OK",
            kind: "text/html; charset=utf-8",
            body: body.into_bytes(),
        }
    }

    pub fn png(body: Vec<u8>) -> Reply {
        Reply {
            status: "200 OK",
            kind: "image/png",
            body,
        }
    }

    pub fn missing() -> Reply {
        Reply {
            status: "404 Not Found",
            kind: "text/plain",
            body: b"Not here".to_vec(),
        }
    }
}

/// The most a phone may send: a form's key and model, with room to spare.
const BODY_MAX: usize = 4096;

impl PhonePage {
    /// Serves Ask on Phone's page for `hint` at `ip`. `picture` gives the screenshot as a PNG,
    /// taken on the page's thread before the first phone is answered.
    pub fn open(
        ip: IpAddr,
        hint: Hint,
        picture: impl FnOnce() -> Option<Vec<u8>> + Send + 'static,
    ) -> io::Result<PhonePage> {
        PhonePage::serve(ip, "omega-hint-page", move || {
            let png = picture();
            let html = page(&hint, png.is_some());
            move |request: &Request| match (request.path.as_str(), &png) {
                ("/", _) => Reply::html(html.clone()),
                ("/screen.png", Some(png)) => Reply::png(png.clone()),
                _ => Reply::missing(),
            }
        })
    }

    /// Serves a page at `ip`, on a thread named `thread`, at a path no one could guess: `setup`
    /// runs on that thread first and gives what answers each request there; any other path is
    /// not found.
    pub fn serve<F>(
        ip: IpAddr,
        thread: &str,
        setup: impl FnOnce() -> F + Send + 'static,
    ) -> io::Result<PhonePage>
    where
        F: FnMut(&Request) -> Reply,
    {
        // the web's own port, which an address need not name, where it is free
        let listener = PORTS
            .iter()
            .find_map(|&port| TcpListener::bind(SocketAddr::new(ip, port)).ok())
            .map_or_else(|| TcpListener::bind(SocketAddr::new(ip, 0)), Ok)?;
        listener.set_nonblocking(true)?;
        let port = match listener.local_addr()?.port() {
            80 => String::new(),
            port => format!(":{port}"),
        };
        let token = token();
        let url = match ip {
            IpAddr::V4(_) => format!("http://{ip}{port}/{token}/"),
            IpAddr::V6(_) => format!("http://[{ip}]{port}/{token}/"),
        };
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        std::thread::Builder::new()
            .name(thread.into())
            .spawn(move || {
                let mut reply = setup();
                serve(&listener, &token, &mut reply, &stopped);
            })?;
        Ok(PhonePage { url, stop })
    }

    /// The address the QR code holds.
    pub fn url(&self) -> &str {
        &self.url
    }

    /// The address as typed into a computer's browser: no scheme, no closing slash.
    pub fn typed(&self) -> &str {
        typed(&self.url)
    }
}

/// `url` as typed into a browser's address bar, which adds the scheme itself.
pub fn typed(url: &str) -> &str {
    url.trim_start_matches("http://").trim_end_matches('/')
}

impl Drop for PhonePage {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

/// The ports a page is served on, the first that is free: the web's own, which a browser takes
/// unnamed, then its usual other. Where neither is, any.
const PORTS: [u16; 2] = [80, 8080];

/// The letters a path is made of: none that reads as another, as 1 and l or 0 and o.
const TOKEN_LETTERS: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";

/// A path short enough to type off the screen, and one of some 28 million: a page is served for
/// minutes and on the home Wi-Fi only, so not to be guessed in that time.
fn token() -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    let mut h = RandomState::new().build_hasher();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    h.write_u128(now.as_nanos());
    let mut n = h.finish();
    (0..5)
        .map(|_| {
            let letter = TOKEN_LETTERS[(n % TOKEN_LETTERS.len() as u64) as usize];
            n /= TOKEN_LETTERS.len() as u64;
            letter as char
        })
        .collect()
}

fn serve(
    listener: &TcpListener,
    token: &str,
    reply: &mut dyn FnMut(&Request) -> Reply,
    stop: &AtomicBool,
) {
    let until = Instant::now() + OPEN_FOR;
    while !stop.load(Ordering::Acquire) && Instant::now() < until {
        match listener.accept() {
            Ok((stream, _)) => {
                if let Err(e) = answer(stream, token, reply) {
                    crate::log!("phone page: {e}");
                }
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => std::thread::sleep(POLL),
            Err(e) => {
                crate::log!("phone page: {e}");
                std::thread::sleep(POLL);
            }
        }
    }
}

/// Answers one request: through `reply` under the page's path, not found anywhere else.
fn answer(
    mut stream: TcpStream,
    token: &str,
    reply: &mut dyn FnMut(&Request) -> Reply,
) -> io::Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;
    let mut moved = None;
    let answer = match read_request(&mut stream)? {
        Some(request) => match request.path.strip_prefix(&format!("/{token}")) {
            Some(path) if path.starts_with('/') => reply(&Request {
                path: path.to_string(),
                ..request
            }),
            // typed without its closing slash: sent on to it, for the page's links to work
            Some("") => {
                moved = Some(format!("Location: /{token}/\r\n"));
                Reply {
                    status: "303 See Other",
                    kind: "text/plain",
                    body: Vec::new(),
                }
            }
            _ => Reply::missing(),
        },
        None => Reply::missing(),
    };
    write!(
        stream,
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\n{}\
         Cache-Control: no-store\r\nConnection: close\r\n\r\n",
        answer.status,
        answer.kind,
        answer.body.len(),
        moved.unwrap_or_default()
    )?;
    stream.write_all(&answer.body)?;
    stream.flush()
}

/// A GET or a POST, with a POST's body as long as its Content-Length says, up to
/// [`BODY_MAX`]; none for anything else.
fn read_request(stream: &mut TcpStream) -> io::Result<Option<Request>> {
    let mut got = Vec::new();
    let mut buf = [0u8; 1024];
    let head_end = loop {
        if let Some(at) = got.windows(4).position(|w| w == b"\r\n\r\n") {
            break at + 4;
        }
        if got.len() > 8192 {
            return Ok(None);
        }
        match stream.read(&mut buf)? {
            0 => return Ok(None),
            n => got.extend_from_slice(&buf[..n]),
        }
    };
    let head = String::from_utf8_lossy(&got[..head_end]).into_owned();
    let mut words = head.split(' ');
    let post = match words.next() {
        Some("GET") => false,
        Some("POST") => true,
        _ => return Ok(None),
    };
    let path = words.next().unwrap_or("").to_string();
    let length = head
        .lines()
        .filter_map(|l| l.split_once(':'))
        .find(|(name, _)| name.trim().eq_ignore_ascii_case("content-length"))
        .and_then(|(_, v)| v.trim().parse::<usize>().ok())
        .unwrap_or(0);
    if length > BODY_MAX {
        return Ok(None);
    }
    let mut body = got[head_end..].to_vec();
    while body.len() < length {
        match stream.read(&mut buf)? {
            0 => break,
            n => body.extend_from_slice(&buf[..n]),
        }
    }
    body.truncate(length);
    Ok(Some(Request { post, path, body }))
}

/// A form's fields as a browser posts them, `name=value&...`, each decoded.
pub fn form_fields(body: &[u8]) -> Vec<(String, String)> {
    String::from_utf8_lossy(body)
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .map(|(name, value)| (decoded(name), decoded(value)))
        .collect()
}

/// `text` as a form encodes it, a plus a space and `%XX` a byte, decoded.
fn decoded(text: &str) -> String {
    let hex = |b: u8| (b as char).to_digit(16).map(|d| d as u8);
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let pair = bytes
            .get(i + 1)
            .copied()
            .and_then(hex)
            .zip(bytes.get(i + 2).copied().and_then(hex));
        match (bytes[i], pair) {
            (b'+', _) => out.push(b' '),
            (b'%', Some((hi, lo))) => {
                out.push(hi << 4 | lo);
                i += 2;
            }
            (b, _) => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `text` safe in HTML, in an element or an attribute.
pub(crate) fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// The page: the game, the screenshot if there is one, the question, and the chat apps. Each
/// app's button copies the question before it opens the app.
pub fn page(hint: &Hint, picture: bool) -> String {
    let question = hint.question(picture);
    let mut apps = String::new();
    for chat in Chat::ALL {
        let _ = write!(
            apps,
            "<a class=\"ask\" href=\"{}\">Ask {}</a>",
            escaped(&chat.link(&question)),
            chat.name()
        );
    }
    let (shot, steps) = match picture {
        true => (
            "<img src=\"screen.png\" alt=\"The handheld's screen\">",
            "<li>Hold the picture to copy or save it.</li>\
             <li>Tap an app: the question is copied as it opens.</li>\
             <li>Paste the question and attach the picture.</li>",
        ),
        false => (
            "",
            "<li>Tap an app: the question is copied as it opens.</li>\
             <li>Paste the question.</li>",
        ),
    };
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
         <title>Game Hint: {game}</title><style>{STYLE}</style></head><body>\
         <h1>{game}</h1><p class=\"system\">{system}</p>{shot}<ol>{steps}</ol>\
         <textarea id=\"q\" readonly>{q}</textarea><div class=\"apps\">{apps}</div>\
         <script>{SCRIPT}</script></body></html>",
        game = escaped(&hint.game),
        system = escaped(&hint.system),
        q = escaped(&question),
    )
}

pub(crate) const STYLE: &str =
    "body{margin:0 auto;max-width:34rem;padding:1rem;font:16px/1.4 system-ui,\
sans-serif;background:#111;color:#eee;overflow-wrap:anywhere}h1{font-size:1.3rem;margin:0}.system{margin:0 0 1rem;\
color:#aaa}img{width:100%;image-rendering:pixelated;border-radius:.4rem}ol{padding-left:1.3rem}\
textarea{box-sizing:border-box;width:100%;height:7rem;font:inherit;background:#222;color:#eee;\
border:1px solid #444;border-radius:.4rem;padding:.5rem}a.ask{display:block;margin:.5rem 0;\
padding:.7rem;border-radius:.4rem;background:#333;color:#fff;text-align:center;\
text-decoration:none}.apps{display:grid;grid-template-columns:1fr 1fr;gap:0 .5rem}";

/// Copies the question as an app's button is tapped. The page is plain HTTP on the Wi-Fi,
/// where the clipboard API is not offered, so the text is selected and copied the old way.
const SCRIPT: &str = "function copy(){var q=document.getElementById('q');\
if(navigator.clipboard&&window.isSecureContext){navigator.clipboard.writeText(q.value);return}\
q.removeAttribute('readonly');q.select();q.setSelectionRange(0,q.value.length);\
try{document.execCommand('copy')}catch(e){}q.setAttribute('readonly','');q.blur()}\
document.querySelectorAll('a.ask').forEach(function(a){a.addEventListener('click',copy)})";

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn hint() -> Hint {
        Hint {
            game: "Tom & Jerry <Advance>".into(),
            system: "Game Boy Advance".into(),
            progress: None,
        }
    }

    fn get(url: &str) -> String {
        let rest = url.strip_prefix("http://").unwrap();
        let (host, path) = rest.split_at(rest.find('/').unwrap());
        let mut s = TcpStream::connect(host).unwrap();
        write!(s, "GET {path} HTTP/1.1\r\nHost: {host}\r\n\r\n").unwrap();
        let mut out = Vec::new();
        s.read_to_end(&mut out).unwrap();
        String::from_utf8_lossy(&out).into_owned()
    }

    #[test]
    fn the_page_names_the_game_escaped_and_offers_every_chat_app() {
        let html = page(&hint(), true);
        assert!(html.contains("<h1>Tom &amp; Jerry &lt;Advance&gt;</h1>"));
        assert!(html.contains("screen.png"));
        for chat in Chat::ALL {
            assert!(
                html.contains(&format!("Ask {}</a>", chat.name())),
                "{chat:?}"
            );
        }
        assert!(html.contains("href=\"https://claude.ai/new?q="));
        assert!(!page(&hint(), false).contains("screen.png"));
    }

    #[test]
    fn the_handheld_serves_the_page_and_its_picture_only_at_their_path() {
        let ip: IpAddr = "127.0.0.1".parse().unwrap();
        let served = PhonePage::open(ip, hint(), || Some(b"PNG!".to_vec())).unwrap();
        let url = served.url().to_string();
        assert!(get(&url).contains("<h1>Tom &amp; Jerry"));
        assert!(get(&format!("{url}screen.png")).ends_with("PNG!"));
        let elsewhere = url.rsplitn(3, '/').nth(2).unwrap().to_string() + "/";
        assert!(get(&elsewhere).starts_with("HTTP/1.1 404"));
        // typed on a computer, without the closing slash: sent on to the page
        let bare = get(url.trim_end_matches('/'));
        assert!(bare.starts_with("HTTP/1.1 303"), "{bare}");
        let token = url.trim_end_matches('/').rsplit('/').next().unwrap();
        assert!(bare.contains(&format!("Location: /{token}/\r\n")), "{bare}");
    }

    /// Every page the handheld serves fits a phone's screen: laid out at the phone's own width,
    /// its picture and boxes no wider than the page, and a long word, as a game's name or an
    /// address, broken rather than run past the edge.
    pub(crate) fn fits_a_phone(html: &str) {
        assert!(
            html.contains(
                "<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">"
            ),
            "no viewport"
        );
        assert!(
            html.contains("overflow-wrap:anywhere"),
            "long words run past the edge"
        );
        assert!(
            html.contains("img{width:100%"),
            "the picture is not held to the page"
        );
        // a width is the page's whole, or a most it may take: none set to more than a phone has
        for (at, _) in html.match_indices("width:") {
            let shown = &html[at.saturating_sub(4)..(at + 16).min(html.len())];
            let most = html[..at].ends_with("max-");
            assert!(
                most || html[at + "width:".len()..].starts_with("100%"),
                "a fixed width: {shown}"
            );
        }
    }

    #[test]
    fn the_page_fits_a_phone() {
        let long = Hint {
            game: "Pokemon Mystery Dungeon - Explorers of Sky (Europe) (En,Fr,De,Es,It)".into(),
            ..hint()
        };
        fits_a_phone(&page(&long, true));
    }

    #[test]
    fn the_address_is_short_to_type() {
        let ip: IpAddr = "127.0.0.1".parse().unwrap();
        let served = PhonePage::open(ip, hint(), || None).unwrap();
        let address = served.typed();
        assert!(address.starts_with("127.0.0.1"), "{address}");
        let token = address.rsplit('/').next().unwrap();
        assert_eq!(token.len(), 5, "{address}");
        assert!(
            token.bytes().all(|b| TOKEN_LETTERS.contains(&b)),
            "{address}"
        );
        assert_eq!(typed("http://192.168.1.213/k7m2p/"), "192.168.1.213/k7m2p");
    }
}
