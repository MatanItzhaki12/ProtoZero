//! The setup's page, which a phone or a computer opens from HOW TO CONTINUE's On a Phone or
//! Computer (setup.rs) to set the handheld up from a bigger screen: games, BIOS files and a
//! Switch's `prod.keys` sent over the Wi-Fi a piece at a time (upload.rs, route.rs), the
//! RetroAchievements and ScreenScraper accounts checked with their services before they are
//! kept (accounts.rs), and Game Hint's AI key. The page itself is page.rs.
//!
//! It is served by the handheld's web server (web_server.rs) for as long as the handheld shows
//! its QR code, paired with the first browser to open it. The handheld follows it through
//! [`SetupWeb::progress`], for its rows, and [`SetupWeb::take`], for what the page did that it
//! must act on: an account to sign in with, or the page's "I'm done".
//!
//! On an open Wi-Fi, which anyone near can listen to, the page offers no sign-in at all and
//! says to type them on the handheld instead.

use std::io::{self, Read};
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::hint_ai::Provider;
use crate::hint_phone::form_fields;
use crate::json::quote;
use crate::label_sync::Account;
use crate::web_server::{Config, Method, Reply, Request, WebServer};

pub mod accounts;
pub mod page;
pub mod route;
pub mod upload;

pub use accounts::{Checks, LiveChecks};

/// How long the page answers with no request before it stops by itself.
pub const IDLE: Duration = Duration::from_secs(30 * 60);

/// How many browsers are answered at once: a file sent and the page asking how it goes, from a
/// phone and a computer both.
const CONNS: usize = 4;

/// The letters of the QR code's path, and of the one typed into a computer's browser.
const LONG_TOKEN: usize = 12;
const SHORT_TOKEN: usize = 6;

/// The longest form the page posts: a user name and password, or an API key and model.
const FORM_MAX: u64 = 4096;

/// How long after its last piece a file still counts as being sent, the page between pieces.
const SENDING_FOR: Duration = Duration::from_secs(60);

/// What the handheld shows of what the page has sent.
#[derive(Clone, Debug, Default)]
pub struct Progress {
    /// Files that have all arrived and are in place.
    pub arrived: usize,
    /// The file written to last, and how far it has come.
    pub sending: Option<Sending>,
}

#[derive(Clone, Debug)]
pub struct Sending {
    pub name: String,
    pub got: u64,
    pub size: u64,
    pub at: Instant,
}

impl Progress {
    /// A file is on its way: not all arrived, and a piece of it came lately.
    pub fn uploading(&self) -> bool {
        self.sending
            .as_ref()
            .is_some_and(|s| s.got < s.size && s.at.elapsed() < SENDING_FOR)
    }
}

/// What the page did that the handheld acts on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WebEvent {
    /// The page's "I'm done".
    Done,
    /// RetroAchievements took this user, whose token is kept.
    Cheevos(String),
    /// ScreenScraper took this account, which is kept.
    Scraper(Account),
    /// An AI key was kept for this service.
    AiKey(Provider),
}

/// The room left on the card at its root, in bytes, where it can be told.
pub type FreeSpace = Arc<dyn Fn(&Path) -> Option<u64> + Send + Sync>;

/// What the page is served with.
pub struct Options {
    pub root: PathBuf,
    /// The Wi-Fi joined is open: the page offers no sign-ins.
    pub open_wifi: bool,
    pub checks: Arc<dyn Checks>,
    pub free: FreeSpace,
}

/// The page while it is served; dropping it stops the server.
pub struct SetupWeb {
    server: WebServer,
    progress: Arc<Mutex<Progress>>,
    events: Receiver<WebEvent>,
}

/// What every request to the page shares.
struct Site {
    options: Options,
    progress: Arc<Mutex<Progress>>,
    writing: upload::Writing,
    told: Mutex<Sender<WebEvent>>,
}

impl SetupWeb {
    /// Serves the page at `ip`.
    pub fn open(ip: IpAddr, options: Options) -> io::Result<SetupWeb> {
        let progress = Arc::new(Mutex::new(Progress::default()));
        let (told, events) = channel();
        let config = Config {
            thread: "omega-setup-page",
            conns: CONNS,
            idle: IDLE,
            open_for: None,
            body_max: upload::CHUNK_MAX,
            long: LONG_TOKEN,
            short: SHORT_TOKEN,
            pairing: true,
        };
        let shared = progress.clone();
        let server = WebServer::start(ip, config, move || {
            let site = Site {
                options,
                progress: shared,
                writing: upload::Writing::default(),
                told: Mutex::new(told),
            };
            move |request: &mut Request<'_>| site.answer(request)
        })?;
        Ok(SetupWeb {
            server,
            progress,
            events,
        })
    }

    /// The address the QR code holds.
    pub fn url(&self) -> &str {
        self.server.url()
    }

    /// The address typed into a computer's browser.
    pub fn typed(&self) -> &str {
        self.server.typed()
    }

    pub fn progress(&self) -> Progress {
        self.progress
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// A file is on its way to the card.
    pub fn uploading(&self) -> bool {
        self.progress().uploading()
    }

    /// What the page did since the last look.
    pub fn take(&self) -> Vec<WebEvent> {
        self.events.try_iter().collect()
    }

    /// Another device waits to be let in.
    pub fn knocking(&self) -> bool {
        self.server.knocking()
    }

    /// Y on the handheld: lets the device waiting in.
    pub fn admit(&self) -> bool {
        self.server.admit()
    }

    /// Still served: not stopped for being idle.
    pub fn running(&self) -> bool {
        self.server.running()
    }
}

impl Site {
    fn answer(&self, request: &mut Request<'_>) -> Reply {
        let card = upload::Card {
            root: &self.options.root,
            free: &*self.options.free,
            writing: &self.writing,
            progress: &self.progress,
        };
        match (request.method, request.path.as_str()) {
            (Method::Get, "/") => Reply::html(page::page(&page::Shown {
                sign_ins: !self.options.open_wifi,
                scraper: self.options.checks.has_scraper(),
            })),
            (Method::Get, "/status") => self.status(),
            (Method::Post, "/begin") => upload::begin(&card, &upload::Asked::of(&request.query)),
            (Method::Put, "/put") => {
                let asked = upload::Asked::of(&request.query);
                upload::put(&card, &asked, request)
            }
            (Method::Post, "/done") => {
                self.tell(WebEvent::Done);
                Reply::json("200 OK", "{\"ok\":true}".into())
            }
            (Method::Post, form @ ("/cheevos" | "/scraper" | "/aikey")) => {
                let form = form.to_string();
                match read_form(request) {
                    Some(fields) => self.form(&form, &fields),
                    None => said("413 Content Too Large", false, "Too long"),
                }
            }
            _ => Reply::missing(),
        }
    }

    fn tell(&self, event: WebEvent) {
        let _ = self
            .told
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .send(event);
    }

    /// How things stand, for the page to show: the room left, the files arrived, and the one
    /// on its way.
    fn status(&self) -> Reply {
        let progress = self
            .progress
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        let free = (self.options.free)(&self.options.root)
            .map_or_else(|| "null".to_string(), |f| f.to_string());
        let sending = progress.sending.as_ref().map_or_else(
            || "null".to_string(),
            |s| {
                format!(
                    "{{\"name\":{},\"got\":{},\"size\":{}}}",
                    quote(&s.name),
                    s.got,
                    s.size
                )
            },
        );
        Reply::json(
            "200 OK",
            format!(
                "{{\"free\":{free},\"arrived\":{},\"sending\":{sending}}}",
                progress.arrived
            ),
        )
    }

    /// A sign-in or a key from the page's forms, checked and kept. Never a password back.
    fn form(&self, form: &str, fields: &[(String, String)]) -> Reply {
        if self.options.open_wifi {
            return said(
                "403 Forbidden",
                false,
                "This Wi-Fi is open: type it on the handheld instead",
            );
        }
        let field = |name: &str| {
            fields
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, v)| v.trim().to_string())
                .unwrap_or_default()
        };
        let root = &self.options.root;
        match form {
            "/cheevos" => {
                let (user, password) = (field("user"), field("password"));
                if user.is_empty() || password.is_empty() {
                    return said("422 Unprocessable Content", false, "Type both");
                }
                match self.options.checks.cheevos(&user, &password) {
                    Ok((name, token)) => {
                        if crate::achievements::Account::keep_token(root, &name, &token).is_err() {
                            return said("500 Internal Server Error", false, "Could not keep it");
                        }
                        self.tell(WebEvent::Cheevos(name.clone()));
                        said("200 OK", true, &format!("Signed in as {name}"))
                    }
                    Err(why) => said("422 Unprocessable Content", false, &why),
                }
            }
            "/scraper" => {
                if !self.options.checks.has_scraper() {
                    return Reply::missing();
                }
                let account = Account {
                    user: field("user"),
                    password: field("password"),
                };
                if account.user.is_empty() || account.password.is_empty() {
                    return said("422 Unprocessable Content", false, "Type both");
                }
                match self.options.checks.scraper(&account) {
                    Ok(()) => {
                        if account.save(root).is_err() {
                            return said("500 Internal Server Error", false, "Could not keep it");
                        }
                        let line = format!("Signed in as {}", account.user);
                        self.tell(WebEvent::Scraper(account));
                        said("200 OK", true, &line)
                    }
                    Err(why) => said("422 Unprocessable Content", false, &why),
                }
            }
            _ => {
                let Some(provider) = Provider::of(&field("provider")) else {
                    return said("422 Unprocessable Content", false, "Pick a service");
                };
                let body = format!(
                    "key={}&model={}",
                    crate::label_sync::escape(&field("key")),
                    crate::label_sync::escape(&field("model"))
                );
                match crate::hint_key_page::pasted(body.as_bytes(), provider) {
                    Ok(pasted) => {
                        let kept = crate::hint_ai::keep(root, provider, "key", &pasted.key)
                            .and_then(|()| {
                                crate::hint_ai::keep(root, provider, "model", &pasted.model)
                            });
                        if kept.is_err() {
                            return said("500 Internal Server Error", false, "Could not keep it");
                        }
                        self.tell(WebEvent::AiKey(provider));
                        said(
                            "200 OK",
                            true,
                            &format!("Game Hint asks {}", provider.name()),
                        )
                    }
                    Err(why) => said("422 Unprocessable Content", false, why),
                }
            }
        }
    }
}

/// A form's answer: whether it was taken, and what to say.
fn said(status: &'static str, ok: bool, line: &str) -> Reply {
    Reply::json(status, format!("{{\"ok\":{ok},\"said\":{}}}", quote(line)))
}

/// A form's fields, read whole: none for one longer than any the page posts.
fn read_form(request: &mut Request<'_>) -> Option<Vec<(String, String)>> {
    if request.length > FORM_MAX {
        return None;
    }
    let mut body = Vec::new();
    request.body.take(FORM_MAX).read_to_end(&mut body).ok()?;
    Some(form_fields(&body))
}

#[cfg(test)]
mod tests;
