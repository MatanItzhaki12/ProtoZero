//! Ask on Phone's page, served from the handheld on the Wi-Fi while the QR code is up: the
//! screenshot of the game, the question, and a button for each chat app that copies the question
//! and opens the app, where the player pastes it and attaches the picture. A QR code carries only
//! text, and no chat app's link takes a picture, so the phone fetches them from the handheld.
//!
//! The page is at a path no one could guess, on a port the system picks, and answers only while
//! the QR code is up (or for [`OPEN_FOR`] at most): leaving the page stops it.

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

/// The page while it is served; dropping it stops the server.
pub struct PhonePage {
    url: String,
    stop: Arc<AtomicBool>,
}

impl PhonePage {
    /// Serves the page for `hint` at `ip`, `chat` the first of its apps, on a thread of its own.
    /// `picture` gives the screenshot as a PNG, taken on that thread before the first phone is
    /// answered.
    pub fn open(
        ip: IpAddr,
        hint: Hint,
        chat: Chat,
        picture: impl FnOnce() -> Option<Vec<u8>> + Send + 'static,
    ) -> io::Result<PhonePage> {
        let listener = TcpListener::bind(SocketAddr::new(ip, 0))?;
        listener.set_nonblocking(true)?;
        let port = listener.local_addr()?.port();
        let token = token();
        let url = match ip {
            IpAddr::V4(_) => format!("http://{ip}:{port}/{token}/"),
            IpAddr::V6(_) => format!("http://[{ip}]:{port}/{token}/"),
        };
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        std::thread::Builder::new()
            .name("omega-hint-page".into())
            .spawn(move || {
                let png = picture();
                let html = page(&hint, chat, png.is_some());
                serve(&listener, &token, &html, png.as_deref(), &stopped);
            })?;
        Ok(PhonePage { url, stop })
    }

    /// The address the QR code holds.
    pub fn url(&self) -> &str {
        &self.url
    }
}

impl Drop for PhonePage {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

/// A path no one on the network could guess.
fn token() -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    let mut h = RandomState::new().build_hasher();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    h.write_u128(now.as_nanos());
    format!("{:016x}", h.finish())
}

fn serve(listener: &TcpListener, token: &str, html: &str, png: Option<&[u8]>, stop: &AtomicBool) {
    let until = Instant::now() + OPEN_FOR;
    while !stop.load(Ordering::Acquire) && Instant::now() < until {
        match listener.accept() {
            Ok((stream, _)) => {
                if let Err(e) = answer(stream, token, html, png) {
                    crate::log!("hint page: {e}");
                }
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => std::thread::sleep(POLL),
            Err(e) => {
                crate::log!("hint page: {e}");
                std::thread::sleep(POLL);
            }
        }
    }
}

/// Answers one request: the page, its picture, or nothing for any other path.
fn answer(mut stream: TcpStream, token: &str, html: &str, png: Option<&[u8]>) -> io::Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;
    let mut request = Vec::new();
    let mut buf = [0u8; 1024];
    while !request.windows(4).any(|w| w == b"\r\n\r\n") && request.len() < 8192 {
        match stream.read(&mut buf)? {
            0 => break,
            n => request.extend_from_slice(&buf[..n]),
        }
    }
    let request = String::from_utf8_lossy(&request);
    let path = request
        .strip_prefix("GET ")
        .and_then(|rest| rest.split(' ').next())
        .unwrap_or("");
    let page_at = format!("/{token}/");
    let picture_at = format!("/{token}/screen.png");
    let (status, kind, body): (&str, &str, &[u8]) = match (path, png) {
        (p, _) if p == page_at => ("200 OK", "text/html; charset=utf-8", html.as_bytes()),
        (p, Some(png)) if p == picture_at => ("200 OK", "image/png", png),
        _ => ("404 Not Found", "text/plain", b"Not here"),
    };
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    stream.write_all(body)?;
    stream.flush()
}

/// `text` safe in HTML, in an element or an attribute.
fn escaped(text: &str) -> String {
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

/// The page: the game, the screenshot if there is one, the question, and the chat apps, `chat`
/// first and larger. Each app's button copies the question before it opens the app.
pub fn page(hint: &Hint, chat: Chat, picture: bool) -> String {
    let question = hint.question(picture);
    let button = |c: Chat, class: &str| {
        format!(
            "<a class=\"{class}\" href=\"{}\">Ask {}</a>",
            escaped(&c.link(&question)),
            c.name()
        )
    };
    let others: String = Chat::ALL
        .into_iter()
        .filter(|c| *c != chat)
        .map(|c| button(c, "ask"))
        .collect();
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
         <textarea id=\"q\" readonly>{q}</textarea>{main}<div class=\"others\">{others}</div>\
         <script>{SCRIPT}</script></body></html>",
        game = escaped(&hint.game),
        system = escaped(&hint.system),
        q = escaped(&question),
        main = button(chat, "ask main"),
    )
}

const STYLE: &str = "body{margin:0 auto;max-width:34rem;padding:1rem;font:16px/1.4 system-ui,\
sans-serif;background:#111;color:#eee}h1{font-size:1.3rem;margin:0}.system{margin:0 0 1rem;\
color:#aaa}img{width:100%;image-rendering:pixelated;border-radius:.4rem}ol{padding-left:1.3rem}\
textarea{box-sizing:border-box;width:100%;height:7rem;font:inherit;background:#222;color:#eee;\
border:1px solid #444;border-radius:.4rem;padding:.5rem}a.ask{display:block;margin:.5rem 0;\
padding:.7rem;border-radius:.4rem;background:#333;color:#fff;text-align:center;\
text-decoration:none}a.main{background:#3b6ef5;font-weight:bold;font-size:1.1rem}\
.others{display:grid;grid-template-columns:1fr 1fr;gap:0 .5rem}";

/// Copies the question as an app's button is tapped. The page is plain HTTP on the Wi-Fi,
/// where the clipboard API is not offered, so the text is selected and copied the old way.
const SCRIPT: &str = "function copy(){var q=document.getElementById('q');\
if(navigator.clipboard&&window.isSecureContext){navigator.clipboard.writeText(q.value);return}\
q.removeAttribute('readonly');q.select();q.setSelectionRange(0,q.value.length);\
try{document.execCommand('copy')}catch(e){}q.setAttribute('readonly','');q.blur()}\
document.querySelectorAll('a.ask').forEach(function(a){a.addEventListener('click',copy)})";

#[cfg(test)]
mod tests {
    use super::*;

    fn hint() -> Hint {
        Hint {
            game: "Tom & Jerry <Advance>".into(),
            system: "Game Boy Advance".into(),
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
    fn the_page_names_the_game_escaped_and_puts_the_picked_chat_first() {
        let html = page(&hint(), Chat::Claude, true);
        assert!(html.contains("<h1>Tom &amp; Jerry &lt;Advance&gt;</h1>"));
        assert!(html.contains("screen.png"));
        let main = html.find("ask main").unwrap();
        assert!(html[main..].starts_with("ask main\" href=\"https://claude.ai/new?q="));
        assert!(html.contains("Ask Gemini"));
        assert!(!page(&hint(), Chat::Claude, false).contains("screen.png"));
    }

    #[test]
    fn the_handheld_serves_the_page_and_its_picture_only_at_their_path() {
        let ip: IpAddr = "127.0.0.1".parse().unwrap();
        let served = PhonePage::open(ip, hint(), Chat::ChatGpt, || Some(b"PNG!".to_vec())).unwrap();
        let url = served.url().to_string();
        assert!(get(&url).contains("<h1>Tom &amp; Jerry"));
        assert!(get(&format!("{url}screen.png")).ends_with("PNG!"));
        let elsewhere = url.rsplitn(3, '/').nth(2).unwrap().to_string() + "/";
        assert!(get(&elsewhere).starts_with("HTTP/1.1 404"));
    }
}
