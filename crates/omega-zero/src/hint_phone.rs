//! Ask on Phone's page, served from the handheld on the Wi-Fi while the QR code is up: the
//! screenshot of the game, the question, and a button for each chat app that copies the question
//! and opens the app, where the player pastes it and attaches the picture. A QR code carries only
//! text, and no chat app's link takes a picture, so the phone fetches them from the handheld.
//!
//! The page is at a path no one could guess, on a port the system picks, and answers only while
//! the QR code is up (or for [`OPEN_FOR`] at most): leaving the page stops it. [`PhonePage::serve`]
//! serves any such page through the handheld's web server (web_server.rs); Settings' API key
//! page (hint_key_page.rs) is one too.

use std::fmt::Write as _;
use std::io;
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::Duration;

use crate::hint::{Chat, Hint};
use crate::web_server::{Config, Method, WebServer};

pub use crate::web_server::{lan_address, Reply};

/// How long the page answers at most, should the menu be left open.
pub const OPEN_FOR: Duration = Duration::from_secs(15 * 60);

/// A page while it is served; dropping it stops the server.
pub struct PhonePage {
    server: WebServer,
}

/// A request to a page, its path from the page's own address (`/` for the page itself).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub post: bool,
    pub path: String,
    pub body: Vec<u8>,
}

/// The most a phone may send: a form's key and model, with room to spare.
const BODY_MAX: u64 = 4096;

/// The letters of a page's path: short enough to type off the screen, and one of some 28
/// million. A page is served for minutes and on the home Wi-Fi only, wrong guesses are slowed,
/// so not to be guessed in that time.
const TOKEN_LEN: usize = 5;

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
    /// runs on that thread first and gives what answers each request there, one at a time; any
    /// other path is not found. A GET or a POST is answered, a POST's body read whole.
    pub fn serve<F>(
        ip: IpAddr,
        thread: &'static str,
        setup: impl FnOnce() -> F + Send + 'static,
    ) -> io::Result<PhonePage>
    where
        F: FnMut(&Request) -> Reply + Send + 'static,
    {
        let config = Config {
            thread,
            // a phone asks for the page and its picture at once, and a connection just answered
            // can still be counted for a moment; the answers still run one at a time, below
            conns: 4,
            idle: OPEN_FOR,
            open_for: Some(OPEN_FOR),
            body_max: BODY_MAX,
            long: 0,
            short: TOKEN_LEN,
            pairing: false,
        };
        let server = WebServer::start(ip, config, move || {
            let reply = Mutex::new(setup());
            move |request: &mut crate::web_server::Request<'_>| {
                let post = match request.method {
                    Method::Get => false,
                    Method::Post => true,
                    Method::Put => return Reply::missing(),
                };
                let mut body = Vec::new();
                if request.body.read_to_end(&mut body).is_err() {
                    return Reply::missing();
                }
                let asked = Request {
                    post,
                    path: request.path.clone(),
                    body,
                };
                let mut reply = reply
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                reply(&asked)
            }
        })?;
        Ok(PhonePage { server })
    }

    /// The address the QR code holds.
    pub fn url(&self) -> &str {
        self.server.url()
    }

    /// The address as typed into a computer's browser: no scheme, no closing slash.
    pub fn typed(&self) -> &str {
        self.server.typed()
    }
}

/// `url` as typed into a browser's address bar, which adds the scheme itself.
pub fn typed(url: &str) -> &str {
    url.trim_start_matches("http://").trim_end_matches('/')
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
        crate::web_server::tests::ask("GET", url, "", b"")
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

    #[test]
    fn a_second_connection_is_answered_while_one_is_still_open() {
        let ip: IpAddr = "127.0.0.1".parse().unwrap();
        let served = PhonePage::open(ip, hint(), || Some(b"PNG!".to_vec())).unwrap();
        let url = served.url().to_string();
        let at = url
            .strip_prefix("http://")
            .unwrap()
            .split('/')
            .next()
            .unwrap();
        // a phone's first connection, open and not yet asking, as it fetches the page
        let _first = std::net::TcpStream::connect(at).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(200));
        let picture = get(&format!("{url}screen.png"));
        assert!(picture.ends_with("PNG!"), "{picture}");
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
            token
                .bytes()
                .all(|b| crate::web_server::TOKEN_LETTERS.contains(&b)),
            "{address}"
        );
        assert_eq!(typed("http://192.168.1.213/k7m2p/"), "192.168.1.213/k7m2p");
    }
}
