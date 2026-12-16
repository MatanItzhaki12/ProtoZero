//! The small HTTP server the handheld runs on the home Wi-Fi for a page a phone or a computer
//! opens: Game Hint's Ask on Phone (hint_phone.rs), Settings' API key page (hint_key_page.rs)
//! and the setup's page (setup_web/).
//!
//! A page is served at a path no one could guess, on a port the system picks where the web's
//! own is taken, and only while the handheld shows it: dropping the [`WebServer`] stops it, and
//! it stops by itself once no one has asked anything for [`Config::idle`]. It answers a few
//! browsers at once, each request on a thread of its own, and hands a request's body to the
//! page as it arrives, so a game of a gigabyte is written to the card a piece at a time and never
//! held whole.
//!
//! Only the home network is answered: a request from an address that is not a private one is
//! turned away, and so is one that names another host, as a page elsewhere on the web would
//! when it points its own name at the handheld. A wrong path costs a pause, and too many from
//! one address shut it out for a while. A page that asks for it pairs with the first browser to
//! open it, by a cookie; another device is let in only once Y on the handheld says so.

use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How often the server looks for a browser, and for being told to stop.
const POLL: Duration = Duration::from_millis(25);

/// The longest a request's line and headers may run.
const HEAD_MAX: usize = 8192;

/// How long a browser may take over its request's headers, and over each piece of its body.
const HEAD_WAIT: Duration = Duration::from_secs(10);
const BODY_WAIT: Duration = Duration::from_secs(30);

/// How many wrong paths one address may ask for before it is shut out, and for how long.
const FAILS_MAX: u32 = 8;
const SHUT_OUT: Duration = Duration::from_secs(60);

/// The pause before a wrong path is answered, so paths cannot be tried quickly.
const FAIL_PAUSE: Duration = Duration::from_millis(150);

/// The cookie a paired browser shows.
const COOKIE: &str = "pz_pair";

/// The letters a path is made of: none that reads as another, as 1 and l or 0 and o.
pub const TOKEN_LETTERS: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";

/// The ports a page is served on, the first that is free: the web's own, which a browser takes
/// unnamed, then its usual other. Where neither is, any.
const PORTS: [u16; 2] = [80, 8080];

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

/// Whether `ip` is on a home network, or the handheld itself: a private or link-local
/// address, or the loopback.
pub fn private_peer(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_private() || v4.is_link_local() || v4.is_loopback(),
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return private_peer(IpAddr::V4(v4));
            }
            let first = v6.segments()[0];
            v6.is_loopback() || (first & 0xfe00) == 0xfc00 || (first & 0xffc0) == 0xfe80
        }
    }
}

/// How a page is served.
#[derive(Clone, Debug)]
pub struct Config {
    /// The name of the server's thread, which also makes the page's handler.
    pub thread: &'static str,
    /// How many browsers are answered at once; one more is told to try again.
    pub conns: usize,
    /// How long the server waits for a request before it stops by itself.
    pub idle: Duration,
    /// The longest it answers at all, however busy.
    pub open_for: Option<Duration>,
    /// The longest body a request may send.
    pub body_max: u64,
    /// The letters of the path the QR code holds; none for a page with only the short one.
    pub long: usize,
    /// The letters of the path typed into a computer's browser.
    pub short: usize,
    /// The first browser in is paired by a cookie, and another let in only by
    /// [`WebServer::admit`].
    pub pairing: bool,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Put,
}

/// A request to a page, its path from the page's own address (`/` for the page itself), and
/// its body to read as it arrives.
pub struct Request<'a> {
    pub method: Method,
    pub path: String,
    /// What follows the path's `?`, undecoded.
    pub query: String,
    /// How long the body is, as the browser said.
    pub length: u64,
    pub peer: IpAddr,
    pub body: &'a mut dyn Read,
}

/// What a page answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    pub status: &'static str,
    pub kind: &'static str,
    pub body: Vec<u8>,
    /// Any headers more, each a whole line without its line end.
    pub headers: Vec<String>,
}

impl Reply {
    pub fn new(status: &'static str, kind: &'static str, body: Vec<u8>) -> Reply {
        Reply {
            status,
            kind,
            body,
            headers: Vec::new(),
        }
    }

    pub fn html(body: String) -> Reply {
        Reply::new("200 OK", "text/html; charset=utf-8", body.into_bytes())
    }

    pub fn png(body: Vec<u8>) -> Reply {
        Reply::new("200 OK", "image/png", body)
    }

    pub fn json(status: &'static str, body: String) -> Reply {
        Reply::new(status, "application/json", body.into_bytes())
    }

    pub fn text(status: &'static str, body: &str) -> Reply {
        Reply::new(
            status,
            "text/plain; charset=utf-8",
            body.as_bytes().to_vec(),
        )
    }

    pub fn missing() -> Reply {
        Reply::text("404 Not Found", "Not here")
    }
}

/// What answers a page's requests, on as many threads as browsers ask at once.
pub trait Handler: Send + Sync + 'static {
    fn answer(&self, request: &mut Request<'_>) -> Reply;
}

impl<F> Handler for F
where
    F: Fn(&mut Request<'_>) -> Reply + Send + Sync + 'static,
{
    fn answer(&self, request: &mut Request<'_>) -> Reply {
        self(request)
    }
}

/// A page while it is served; dropping it stops the server.
pub struct WebServer {
    url: String,
    typed: String,
    shared: Arc<Shared>,
}

struct Shared {
    stop: AtomicBool,
    /// The server stopped by itself, idle or out of time.
    ended: AtomicBool,
    active: AtomicUsize,
    gate: Mutex<Gate>,
}

/// Who is let in, and who has asked wrongly.
struct Gate {
    paired: Vec<String>,
    /// The last device turned away for want of pairing, until Y lets it in.
    knocking: Option<IpAddr>,
    admitted: Option<IpAddr>,
    fails: HashMap<IpAddr, (u32, Instant)>,
    last: Instant,
}

/// What a connection needs to know of the server.
struct Site {
    config: Config,
    host: String,
    tokens: Vec<String>,
    shared: Arc<Shared>,
    handler: Arc<dyn Handler>,
}

impl WebServer {
    /// Serves a page at `ip`: `make` runs on the server's thread first and gives what answers
    /// each request under the page's path. Any other path is not found.
    pub fn start<H: Handler>(
        ip: IpAddr,
        config: Config,
        make: impl FnOnce() -> H + Send + 'static,
    ) -> io::Result<WebServer> {
        let listener = PORTS
            .iter()
            .find_map(|&port| TcpListener::bind(SocketAddr::new(ip, port)).ok())
            .map_or_else(|| TcpListener::bind(SocketAddr::new(ip, 0)), Ok)?;
        listener.set_nonblocking(true)?;
        let port = match listener.local_addr()?.port() {
            80 => String::new(),
            port => format!(":{port}"),
        };
        let host = match ip {
            IpAddr::V4(_) => format!("{ip}{port}"),
            IpAddr::V6(_) => format!("[{ip}]{port}"),
        };
        let short = token(config.short.max(1));
        let long = (config.long > 0).then(|| token(config.long));
        let url = format!("http://{host}/{}/", long.as_deref().unwrap_or(&short));
        let typed = format!("{host}/{short}");
        let shared = Arc::new(Shared {
            stop: AtomicBool::new(false),
            ended: AtomicBool::new(false),
            active: AtomicUsize::new(0),
            gate: Mutex::new(Gate {
                paired: Vec::new(),
                knocking: None,
                admitted: None,
                fails: HashMap::new(),
                last: Instant::now(),
            }),
        });
        let tokens = long.into_iter().chain([short]).collect();
        let kept = shared.clone();
        std::thread::Builder::new()
            .name(config.thread.into())
            .spawn(move || {
                let site = Arc::new(Site {
                    handler: Arc::new(make()),
                    config,
                    host,
                    tokens,
                    shared: kept,
                });
                listen(&listener, &site);
                site.shared.ended.store(true, Ordering::Release);
            })?;
        Ok(WebServer { url, typed, shared })
    }

    /// The address the QR code holds.
    pub fn url(&self) -> &str {
        &self.url
    }

    /// The address as typed into a computer's browser: no scheme, no closing slash, and the
    /// short path.
    pub fn typed(&self) -> &str {
        &self.typed
    }

    /// Whether it still answers: not stopped for being idle or out of time.
    pub fn running(&self) -> bool {
        !self.shared.ended.load(Ordering::Acquire)
    }

    /// A device the page turned away for want of pairing, waiting for Y.
    pub fn knocking(&self) -> bool {
        self.gate().knocking.is_some()
    }

    /// Y on the handheld: the device that knocked last is let in on its next request. False
    /// where none has.
    pub fn admit(&self) -> bool {
        let mut gate = self.gate();
        match gate.knocking.take() {
            Some(peer) => {
                gate.admitted = Some(peer);
                true
            }
            None => false,
        }
    }

    fn gate(&self) -> std::sync::MutexGuard<'_, Gate> {
        self.shared
            .gate
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl Drop for WebServer {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Release);
    }
}

/// Bytes from the system's own random source, or, where it cannot be read, from the hasher
/// std seeds at random, crossed with the time.
pub fn random_bytes(n: usize) -> Vec<u8> {
    let mut out = vec![0u8; n];
    if std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut out))
        .is_ok()
    {
        return out;
    }
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    for (i, chunk) in out.chunks_mut(8).enumerate() {
        let mut h = RandomState::new().build_hasher();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        h.write_u128(now.as_nanos());
        h.write_usize(i);
        let bytes = h.finish().to_le_bytes();
        chunk.copy_from_slice(&bytes[..chunk.len()]);
    }
    out
}

/// A path of `len` of [`TOKEN_LETTERS`], each drawn evenly from the random bytes.
pub fn token(len: usize) -> String {
    let n = TOKEN_LETTERS.len();
    // a byte at or past the last whole run of the letters would favor the first few
    let fair = (256 / n * n) as u8;
    let mut out = String::with_capacity(len);
    while out.len() < len {
        for b in random_bytes(len * 2) {
            if b < fair && out.len() < len {
                out.push(TOKEN_LETTERS[b as usize % n] as char);
            }
        }
    }
    out
}

fn listen(listener: &TcpListener, site: &Arc<Site>) {
    let begun = Instant::now();
    let shared = &site.shared;
    loop {
        if shared.stop.load(Ordering::Acquire) {
            return;
        }
        if site
            .config
            .open_for
            .is_some_and(|cap| begun.elapsed() >= cap)
        {
            return;
        }
        let idle = lock(&shared.gate).last.elapsed() >= site.config.idle;
        if idle && shared.active.load(Ordering::Acquire) == 0 {
            return;
        }
        match listener.accept() {
            Ok((stream, peer)) => take(stream, peer.ip(), site),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => std::thread::sleep(POLL),
            Err(e) => {
                crate::log!("{}: {e}", site.config.thread);
                std::thread::sleep(POLL);
            }
        }
    }
}

/// A connection taken: answered on a thread of its own, or told to try again where as many
/// as the server answers at once are already being answered.
fn take(mut stream: TcpStream, peer: IpAddr, site: &Arc<Site>) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    if !private_peer(peer) {
        let _ = respond(
            &mut stream,
            &Reply::text("403 Forbidden", "Home network only"),
            &[],
        );
        return;
    }
    let shared = &site.shared;
    if shared.active.fetch_add(1, Ordering::AcqRel) >= site.config.conns {
        shared.active.fetch_sub(1, Ordering::AcqRel);
        let mut busy = Reply::text("503 Service Unavailable", "Busy: try again");
        busy.headers.push("Retry-After: 1".into());
        let _ = respond(&mut stream, &busy, &[]);
        return;
    }
    let site = site.clone();
    let spawned = std::thread::Builder::new()
        .name(format!("{}-conn", site.config.thread))
        .spawn(move || {
            if let Err(e) = answer(stream, peer, &site) {
                if !matches!(
                    e.kind(),
                    io::ErrorKind::UnexpectedEof
                        | io::ErrorKind::ConnectionReset
                        | io::ErrorKind::BrokenPipe
                ) {
                    crate::log!("{}: {e}", site.config.thread);
                }
            }
            site.shared.active.fetch_sub(1, Ordering::AcqRel);
        });
    if spawned.is_err() {
        shared.active.fetch_sub(1, Ordering::AcqRel);
    }
}

fn lock(gate: &Mutex<Gate>) -> std::sync::MutexGuard<'_, Gate> {
    gate.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A request's line and the headers that matter here.
#[derive(Debug, Default)]
struct Head {
    method: String,
    target: String,
    host: Option<String>,
    length: u64,
    chunked: bool,
    cookie: Option<String>,
    expect: bool,
}

/// Reads up to the end of the headers: the head, and what of the body came with it.
fn read_head(stream: &mut TcpStream) -> io::Result<Option<(Head, Vec<u8>)>> {
    let mut got = Vec::new();
    let mut buf = [0u8; 2048];
    let end = loop {
        if let Some(at) = got.windows(4).position(|w| w == b"\r\n\r\n") {
            break at + 4;
        }
        if got.len() > HEAD_MAX {
            return Ok(None);
        }
        match stream.read(&mut buf)? {
            0 => return Ok(None),
            n => got.extend_from_slice(&buf[..n]),
        }
    };
    let text = String::from_utf8_lossy(&got[..end]).into_owned();
    let mut lines = text.split("\r\n");
    let mut words = lines.next().unwrap_or("").split(' ');
    let mut head = Head {
        method: words.next().unwrap_or("").to_string(),
        target: words.next().unwrap_or("").to_string(),
        ..Head::default()
    };
    for (name, value) in lines.filter_map(|l| l.split_once(':')) {
        let value = value.trim();
        match name.trim().to_ascii_lowercase().as_str() {
            "host" => head.host = Some(value.to_ascii_lowercase()),
            "content-length" => head.length = value.parse().unwrap_or(u64::MAX),
            "transfer-encoding" => head.chunked = !value.eq_ignore_ascii_case("identity"),
            "cookie" => head.cookie = Some(value.to_string()),
            "expect" => head.expect = value.eq_ignore_ascii_case("100-continue"),
            _ => {}
        }
    }
    Ok(Some((head, got[end..].to_vec())))
}

/// The pairing cookie's value among a Cookie header's, if it is there.
fn cookie_value(header: Option<&str>) -> Option<&str> {
    header?
        .split(';')
        .filter_map(|c| c.trim().split_once('='))
        .find(|(name, _)| *name == COOKIE)
        .map(|(_, v)| v.trim())
}

/// Whether the request may go on to the page, and the cookie to pair it with if it is new.
enum Pass {
    In(Option<String>),
    Knock,
}

fn pass(site: &Site, head: &Head, peer: IpAddr) -> Pass {
    if !site.config.pairing {
        return Pass::In(None);
    }
    let mut gate = lock(&site.shared.gate);
    if let Some(shown) = cookie_value(head.cookie.as_deref()) {
        if gate.paired.iter().any(|p| p == shown) {
            return Pass::In(None);
        }
    }
    if gate.paired.is_empty() || gate.admitted == Some(peer) {
        let fresh = token(24);
        gate.paired.push(fresh.clone());
        gate.admitted = None;
        if gate.knocking == Some(peer) {
            gate.knocking = None;
        }
        return Pass::In(Some(fresh));
    }
    gate.knocking = Some(peer);
    Pass::Knock
}

/// What a device not yet let in is shown: the page asks again every few seconds, and comes in
/// once Y on the handheld has let it.
const KNOCK_PAGE: &str = "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
<meta http-equiv=\"refresh\" content=\"3\"><title>Proto-Zero</title><style>body{margin:0 auto;\
max-width:34rem;padding:1rem;font:16px/1.4 system-ui,sans-serif;background:#111;color:#eee;\
overflow-wrap:anywhere}</style></head><body><h1>Another device is set up already</h1>\
<p>Press Y on the handheld to let this one in too. This page goes on by itself.</p></body></html>";

/// Answers one request on its connection.
fn answer(mut stream: TcpStream, peer: IpAddr, site: &Site) -> io::Result<()> {
    stream.set_read_timeout(Some(HEAD_WAIT))?;
    let Some((head, early)) = read_head(&mut stream)? else {
        return Ok(());
    };
    lock(&site.shared.gate).last = Instant::now();
    let host_ok = head.host.as_deref().is_some_and(|h| {
        h == site.host || site.host.find(':').is_none() && h == format!("{}:80", site.host)
    });
    if !host_ok {
        return respond(
            &mut stream,
            &Reply::text("421 Misdirected Request", "Wrong address"),
            &[],
        );
    }
    let shut = {
        let mut gate = lock(&site.shared.gate);
        gate.fails
            .retain(|_, (_, since)| since.elapsed() < SHUT_OUT);
        gate.fails.get(&peer).is_some_and(|(n, _)| *n >= FAILS_MAX)
    };
    if shut {
        return respond(
            &mut stream,
            &Reply::text(
                "429 Too Many Requests",
                "Too many wrong addresses: wait a minute",
            ),
            &[],
        );
    }
    let (path, query) = match head.target.split_once('?') {
        Some((p, q)) => (p.to_string(), q.to_string()),
        None => (head.target.clone(), String::new()),
    };
    let under = site
        .tokens
        .iter()
        .find_map(|t| Some((t, path.strip_prefix('/')?.strip_prefix(t.as_str())?)));
    let (token, rest) = match under {
        Some((token, rest)) if rest.is_empty() || rest.starts_with('/') => (token, rest),
        _ => {
            {
                let mut gate = lock(&site.shared.gate);
                let fail = gate
                    .fails
                    .entry(peer)
                    .or_insert_with(|| (0, Instant::now()));
                fail.0 += 1;
                fail.1 = Instant::now();
            }
            std::thread::sleep(FAIL_PAUSE);
            return respond(&mut stream, &Reply::missing(), &[]);
        }
    };
    // typed without its closing slash: sent on to it, for the page's links to work
    if rest.is_empty() {
        let mut moved = Reply::text("303 See Other", "");
        moved.headers.push(format!("Location: /{token}/"));
        return respond(&mut stream, &moved, &[]);
    }
    let fresh = match pass(site, &head, peer) {
        Pass::In(fresh) => fresh,
        Pass::Knock => {
            let reply = Reply::new(
                "403 Forbidden",
                "text/html; charset=utf-8",
                KNOCK_PAGE.as_bytes().to_vec(),
            );
            return respond(&mut stream, &reply, &[]);
        }
    };
    let cookie: Vec<String> = fresh
        .iter()
        .map(|c| format!("Set-Cookie: {COOKIE}={c}; Path=/; HttpOnly; SameSite=Strict"))
        .collect();
    let method = match head.method.as_str() {
        "GET" => Method::Get,
        "POST" => Method::Post,
        "PUT" => Method::Put,
        _ => {
            let reply = Reply::text("405 Method Not Allowed", "Not here");
            return respond(&mut stream, &reply, &cookie);
        }
    };
    if head.chunked {
        let reply = Reply::text("411 Length Required", "Send the body's length");
        return respond(&mut stream, &reply, &cookie);
    }
    if head.length > site.config.body_max {
        let reply = Reply::text("413 Content Too Large", "Too much at once");
        return respond(&mut stream, &reply, &cookie);
    }
    if head.expect {
        stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n")?;
    }
    stream.set_read_timeout(Some(BODY_WAIT))?;
    let mut body = Body {
        stream: &mut stream,
        early,
        left: head.length,
        stop: &site.shared.stop,
    };
    let reply = site.handler.answer(&mut Request {
        method,
        path: rest.to_string(),
        query,
        length: head.length,
        peer,
        body: &mut body,
    });
    // what the page did not read is read and let go, so the browser is not cut off before it
    // has sent it and misses the answer
    let _ = io::copy(&mut body, &mut io::sink());
    lock(&site.shared.gate).last = Instant::now();
    respond(&mut stream, &reply, &cookie)
}

/// A request's body, read as it arrives: what came with the headers first, then the rest, up
/// to its length. It stops at once once the server is stopped.
struct Body<'a> {
    stream: &'a mut TcpStream,
    early: Vec<u8>,
    left: u64,
    stop: &'a AtomicBool,
}

impl Read for Body<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.left == 0 || buf.is_empty() {
            return Ok(0);
        }
        if self.stop.load(Ordering::Acquire) {
            return Err(io::Error::new(
                io::ErrorKind::ConnectionAborted,
                "server stopped",
            ));
        }
        let most = buf.len().min(self.left.min(usize::MAX as u64) as usize);
        let n = match self.early.is_empty() {
            false => {
                let n = most.min(self.early.len());
                buf[..n].copy_from_slice(&self.early[..n]);
                self.early.drain(..n);
                n
            }
            true => match self.stream.read(&mut buf[..most])? {
                0 => {
                    return Err(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        "the body ended early",
                    ))
                }
                n => n,
            },
        };
        self.left -= n as u64;
        Ok(n)
    }
}

fn respond(stream: &mut TcpStream, reply: &Reply, more: &[String]) -> io::Result<()> {
    let mut head = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\n",
        reply.status,
        reply.kind,
        reply.body.len()
    );
    for line in reply.headers.iter().chain(more) {
        head.push_str(line);
        head.push_str("\r\n");
    }
    head.push_str(
        "Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\n\
         X-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(&reply.body)?;
    stream.flush()?;
    let _ = stream.shutdown(std::net::Shutdown::Write);
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A request as a browser sends it to `url`'s host, with `extra` headers and `body`; the
    /// whole answer, head and all.
    pub(crate) fn ask(method: &str, url: &str, extra: &str, body: &[u8]) -> String {
        let rest = url.strip_prefix("http://").unwrap_or(url);
        let (host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
        let path = if path.is_empty() { "/" } else { path };
        ask_at(host, host, method, path, extra, body)
    }

    /// As [`ask`], to `at`, naming `host`.
    pub(crate) fn ask_at(
        at: &str,
        host: &str,
        method: &str,
        path: &str,
        extra: &str,
        body: &[u8],
    ) -> String {
        let mut s = TcpStream::connect(at).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        write!(
            s,
            "{method} {path} HTTP/1.1\r\nHost: {host}\r\nContent-Length: {}\r\n{extra}\r\n",
            body.len()
        )
        .unwrap();
        s.write_all(body).unwrap();
        let mut out = Vec::new();
        let _ = s.read_to_end(&mut out);
        String::from_utf8_lossy(&out).into_owned()
    }

    fn config() -> Config {
        Config {
            thread: "test-web",
            conns: 4,
            idle: Duration::from_secs(60),
            open_for: None,
            body_max: 1 << 20,
            long: 12,
            short: 6,
            pairing: true,
        }
    }

    fn echo() -> WebServer {
        let ip: IpAddr = "127.0.0.1".parse().unwrap();
        WebServer::start(ip, config(), || {
            |request: &mut Request<'_>| {
                let mut body = Vec::new();
                request.body.read_to_end(&mut body).unwrap();
                Reply::text("200 OK", &format!("{} {}", request.path, body.len()))
            }
        })
        .unwrap()
    }

    fn cookie_of(answer: &str) -> String {
        let line = answer
            .lines()
            .find(|l| l.starts_with("Set-Cookie: "))
            .unwrap_or_else(|| panic!("no cookie: {answer}"));
        line["Set-Cookie: ".len()..]
            .split(';')
            .next()
            .unwrap()
            .to_string()
    }

    #[test]
    fn tokens_come_from_the_letters_and_differ() {
        let a = token(12);
        assert_eq!(a.len(), 12);
        assert!(a.bytes().all(|b| TOKEN_LETTERS.contains(&b)), "{a}");
        assert_ne!(a, token(12));
    }

    #[test]
    fn only_home_addresses_are_answered() {
        for ip in [
            "192.168.1.5",
            "10.0.0.2",
            "172.16.4.1",
            "169.254.1.1",
            "127.0.0.1",
            "fe80::1",
            "fd00::5",
            "::ffff:192.168.0.3",
        ] {
            assert!(private_peer(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["8.8.8.8", "172.32.0.1", "2001:db8::1", "::ffff:1.1.1.1"] {
            assert!(!private_peer(ip.parse().unwrap()), "{ip}");
        }
    }

    #[test]
    fn the_page_answers_at_either_path_and_the_typed_one_is_short() {
        let server = echo();
        let typed = server.typed().to_string();
        assert_eq!(typed.rsplit('/').next().unwrap().len(), 6, "{typed}");
        let long = server
            .url()
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap();
        assert_eq!(long.len(), 12);
        let first = ask("POST", &format!("{}x", server.url()), "", b"hello");
        assert!(first.starts_with("HTTP/1.1 200"), "{first}");
        assert!(first.ends_with("/x 5"), "{first}");
        assert!(first.contains("Cache-Control: no-store"), "{first}");
        let cookie = cookie_of(&first);
        let short = ask(
            "GET",
            &format!("http://{typed}/"),
            &format!("Cookie: {cookie}\r\n"),
            b"",
        );
        assert!(short.starts_with("HTTP/1.1 200"), "{short}");
        let bare = ask("GET", &format!("http://{typed}"), "", b"");
        assert!(bare.starts_with("HTTP/1.1 303"), "{bare}");
    }

    #[test]
    fn a_wrong_host_is_refused() {
        let server = echo();
        let rest = server.url().strip_prefix("http://").unwrap();
        let (at, path) = rest.split_at(rest.find('/').unwrap());
        let answer = ask_at(at, "evil.example", "GET", path, "", b"");
        assert!(answer.starts_with("HTTP/1.1 421"), "{answer}");
        let none = {
            let mut s = TcpStream::connect(at).unwrap();
            write!(s, "GET {path} HTTP/1.1\r\n\r\n").unwrap();
            let mut out = String::new();
            let _ = s.read_to_string(&mut out);
            out
        };
        assert!(none.starts_with("HTTP/1.1 421"), "{none}");
    }

    #[test]
    fn the_first_browser_is_paired_and_another_waits_for_y() {
        let server = echo();
        let url = server.url().to_string();
        let first = ask("GET", &url, "", b"");
        let cookie = cookie_of(&first);
        assert!(first.contains("HttpOnly; SameSite=Strict"), "{first}");
        let again = ask("GET", &url, &format!("Cookie: a=b; {cookie}\r\n"), b"");
        assert!(again.starts_with("HTTP/1.1 200"), "{again}");
        assert!(!again.contains("Set-Cookie"), "{again}");
        let other = ask("GET", &url, "", b"");
        assert!(other.starts_with("HTTP/1.1 403"), "{other}");
        assert!(other.contains("Press Y"), "{other}");
        let forged = ask("GET", &url, "Cookie: pz_pair=guessed\r\n", b"");
        assert!(forged.starts_with("HTTP/1.1 403"), "{forged}");
        assert!(server.knocking());
        assert!(server.admit());
        let let_in = ask("GET", &url, "", b"");
        assert!(let_in.starts_with("HTTP/1.1 200"), "{let_in}");
        assert_ne!(cookie_of(&let_in), cookie);
        assert!(!server.knocking());
        assert!(!server.admit(), "Y let a second device in for nothing");
    }

    #[test]
    fn wrong_paths_shut_the_asker_out() {
        let server = echo();
        let url = server.url().to_string();
        let host = url
            .strip_prefix("http://")
            .unwrap()
            .split('/')
            .next()
            .unwrap();
        for _ in 0..FAILS_MAX {
            let wrong = ask("GET", &format!("http://{host}/aaaaaa/"), "", b"");
            assert!(wrong.starts_with("HTTP/1.1 404"), "{wrong}");
        }
        let right = ask("GET", &url, "", b"");
        assert!(right.starts_with("HTTP/1.1 429"), "{right}");
    }

    #[test]
    fn a_body_too_long_is_refused_unread() {
        let server = echo();
        let mut s = TcpStream::connect(
            server
                .url()
                .strip_prefix("http://")
                .unwrap()
                .split('/')
                .next()
                .unwrap(),
        )
        .unwrap();
        let rest = server.url().strip_prefix("http://").unwrap();
        let (host, path) = rest.split_at(rest.find('/').unwrap());
        write!(
            s,
            "PUT {path}x HTTP/1.1\r\nHost: {host}\r\nContent-Length: {}\r\n\r\n",
            (1u64 << 20) + 1
        )
        .unwrap();
        let mut out = String::new();
        let _ = s.read_to_string(&mut out);
        assert!(out.starts_with("HTTP/1.1 413"), "{out}");
    }

    #[test]
    fn the_server_stops_when_dropped_and_when_idle() {
        let server = echo();
        let at = server
            .url()
            .strip_prefix("http://")
            .unwrap()
            .split('/')
            .next()
            .unwrap()
            .to_string();
        drop(server);
        assert!(gone(&at), "still answering at {at} after it was dropped");
        let ip: IpAddr = "127.0.0.1".parse().unwrap();
        let idle = Config {
            idle: Duration::from_millis(100),
            ..config()
        };
        let server = WebServer::start(ip, idle, || |_: &mut Request<'_>| Reply::missing()).unwrap();
        let until = Instant::now() + Duration::from_secs(5);
        while server.running() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(!server.running(), "an idle server kept on");
    }

    /// Whether nothing answers at `at` any more, within a few seconds.
    pub(crate) fn gone(at: &str) -> bool {
        let until = Instant::now() + Duration::from_secs(5);
        while Instant::now() < until {
            if TcpStream::connect(at).is_err() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }
}
