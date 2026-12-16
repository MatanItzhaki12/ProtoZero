//! Game Hint's pages in the in-game menu (pause_menu.rs draws them): GAME HINT, with the two
//! ways to ask for a hint from where the screen shows the player is: ASK ON PHONE, a QR code
//! that opens a page the handheld serves on the Wi-Fi with the screenshot, the question and the
//! chat apps to ask (hint_phone.rs), and AI HINT, the answer of an AI service asked from the handheld with the
//! player's own key.
//!
//! Left and Right on Ask AI pick the service, as Settings › Gameplay › Game Hints does. Each
//! stands faint while it cannot ask:
//! Ask on Phone off the Wi-Fi, Ask AI while its service has no key, its note saying why.

use std::net::IpAddr;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;

use omega_input::{Action, Btn};

use crate::app::App;
use crate::hint::{Hint, Qr};
use crate::hint_ai::{Ask, Provider};
use crate::hint_phone::PhonePage;
use crate::hint_settings::stepped;
use crate::pause_menu::{PausePage, PauseRow};

/// How many lines of an answer AI HINT shows at once; Up and Down scroll the rest.
pub const ANSWER_LINES: usize = 12;

/// What asks a service: curl on the handheld, a stand-in in tests.
pub type Asker = Arc<dyn Fn(&Ask) -> Result<String, String> + Send + Sync>;

/// Where an Ask AI stands.
#[derive(Default)]
pub enum Answer {
    #[default]
    None,
    /// Asked about the game named, the answer to come on the receiver: kept through the menu
    /// closing, to be kept as that game's last answer.
    Asking(Provider, String, Receiver<Result<String, String>>),
    Answered(Provider, String),
    Failed(Provider, String),
}

/// Game Hint while the menu has it open.
pub struct HintState {
    /// The game in play, read as the page opened.
    pub hint: Option<Hint>,
    /// The QR code ASK ON PHONE shows.
    pub qr: Option<Qr>,
    /// The phone's page, served while the menu is open.
    pub page: Option<PhonePage>,
    /// Settings' page a phone pastes an API key on, served while PASTE KEY is open, and its
    /// QR code.
    pub key_page: Option<crate::hint_key_page::KeyPage>,
    pub key_qr: Option<Qr>,
    pub answer: Answer,
    /// The AI's last answer for the game in play, as kept on the card: read as GAME HINT opens,
    /// replaced by each new one.
    pub last: Option<(Provider, String)>,
    /// How far AI HINT's answer is scrolled, in lines.
    pub scroll: usize,
    pub asker: Asker,
    /// The address the phone's page is served at in place of the Wi-Fi's: for tests, which
    /// join no network.
    pub address: Option<IpAddr>,
}

impl Default for HintState {
    fn default() -> Self {
        HintState {
            hint: None,
            qr: None,
            key_page: None,
            key_qr: None,
            page: None,
            answer: Answer::None,
            last: None,
            scroll: 0,
            asker: Arc::new(crate::hint_ai::ask_with_curl),
            address: None,
        }
    }
}

impl App {
    /// Puts `asker` in place of curl for Ask AI: for tests, which must never send anything.
    pub fn use_hint_asker(
        &mut self,
        asker: impl Fn(&Ask) -> Result<String, String> + Send + Sync + 'static,
    ) {
        self.hint.asker = Arc::new(asker);
    }

    /// Serves Ask on Phone's page at `ip`, as though the handheld were on the Wi-Fi: for tests.
    pub fn use_hint_address(&mut self, ip: IpAddr) {
        self.hint.address = Some(ip);
    }

    /// The AI service Settings › Gameplay › Game Hints picked, with its key, if it has one.
    pub fn hint_provider(&self) -> Option<(Provider, crate::hint_ai::Keyed)> {
        let provider = Provider::of(&self.state.hint_ai)?;
        let keyed = crate::hint_ai::keyed(self.root.as_deref()?, provider);
        (!keyed.key.is_empty()).then_some((provider, keyed))
    }

    /// The game Game Hint asks about, as its page opens.
    pub fn hint(&self) -> Option<&Hint> {
        self.hint.hint.as_ref()
    }

    /// The page the phone's QR code opens, while it is served.
    pub fn phone_page_url(&self) -> Option<&str> {
        self.hint.page.as_ref().map(PhonePage::url)
    }

    /// Reads the game in play, for the page opening.
    pub(crate) fn read_hint(&mut self) {
        self.hint.hint = self.seated_cart().map(|cart| Hint {
            // the file's name without its tags: a cart's header title is a code, as POKEMON EMER
            game: crate::label_sync::title(&cart.stem),
            system: cart.platform.name().to_string(),
            progress: omega_cheevos::rich_presence(),
        });
        self.hint.last = match (self.root.as_deref(), &self.hint.hint) {
            (Some(root), Some(hint)) => crate::hint_ai::last_answer(root, &hint.game),
            _ => None,
        };
    }

    /// The phone can reach the handheld: it is on the Wi-Fi, or a test stands in for it.
    pub(crate) fn phone_reachable(&self) -> bool {
        self.hint.address.is_some() || self.online()
    }

    /// The rows GAME HINT shows: the two ways to ask, and the last answer while there is one.
    pub(crate) fn hint_rows(&self) -> Vec<PauseRow> {
        let mut rows = vec![PauseRow::HintPhone, PauseRow::HintAi];
        if self.hint.last.is_some() {
            rows.push(PauseRow::HintLast);
        }
        rows
    }

    /// Ask on Phone stands faint off the Wi-Fi, and Ask AI while the service picked has no
    /// key, or none is picked.
    pub(crate) fn hint_dim(&self, row: PauseRow) -> bool {
        match row {
            PauseRow::HintPhone => !self.phone_reachable(),
            PauseRow::HintAi => self.hint_provider().is_none(),
            _ => false,
        }
    }

    pub(crate) fn hint_value(&self, row: PauseRow) -> Option<String> {
        match row {
            PauseRow::HintAi => Some(
                Provider::of(&self.state.hint_ai)
                    .map_or("NONE", Provider::word)
                    .to_string(),
            ),
            _ => None,
        }
    }

    /// Left or Right on Ask AI: the service stepped on, kept as Settings keeps it. An answer
    /// from the service before is let go.
    pub(crate) fn change_hint_row(&mut self, row: PauseRow, right: bool) {
        if row != PauseRow::HintAi {
            return;
        }
        let to = stepped(&Provider::ALL, Provider::of(&self.state.hint_ai), right);
        self.state.hint_ai = to.key().to_string();
        if !matches!(self.hint.answer, Answer::Asking(..)) {
            self.hint.answer = Answer::None;
        }
        self.persist();
    }

    /// What a hint row's note says: how it asks, or why it cannot.
    pub(crate) fn hint_note(&self, row: PauseRow) -> Option<String> {
        Some(match row {
            PauseRow::HintPhone if !self.phone_reachable() => {
                "Join a Wi-Fi network first: your phone gets the screenshot from the handheld"
                    .to_string()
            }
            PauseRow::HintPhone => "A QR code opens a page on your phone with the screenshot, the \
                                    question and the AI apps to ask"
                .to_string(),
            PauseRow::HintAi => match (Provider::of(&self.state.hint_ai), self.hint_provider()) {
                (None, _) => "Left and Right pick an AI; its API key goes in Settings › Gameplay \
                              › Game Hints"
                    .to_string(),
                (Some(p), None) => format!(
                    "No {} API key: add one in Settings › Gameplay › Game Hints{}",
                    p.name(),
                    match p {
                        Provider::Gemini => " (free tier)",
                        _ => "",
                    }
                ),
                (Some(p), Some(_)) if !p.sees_pictures() => {
                    format!("Sends the question; {} reads no screenshot", p.name())
                }
                (Some(_), Some(_)) if self.hint.last.is_some() => {
                    "Asks anew from a screenshot, in place of the last answer".to_string()
                }
                (Some(_), Some(_)) => "Sends a screenshot and asks what to do next".to_string(),
            },
            PauseRow::HintLast => match &self.hint.last {
                Some((p, _)) => {
                    format!("What {} said last time, kept until you ask again", p.name())
                }
                None => return None,
            },
            _ => return None,
        })
    }

    /// Serves the phone's page, the screenshot taken on its own thread, and makes the QR code
    /// that opens it: false where it cannot be served.
    fn open_phone_page(&mut self) -> bool {
        let Some(hint) = self.hint().cloned() else {
            return false;
        };
        let Some(ip) = self.hint.address.or_else(crate::hint_phone::lan_address) else {
            return false;
        };
        let snapshot = self.snapshot.as_ref().and_then(|s| s.detached());
        let picture = move || snapshot.and_then(|s| s.thumb());
        match PhonePage::open(ip, hint, picture) {
            Ok(page) => {
                self.hint.qr = Qr::of(page.url());
                self.hint.page = Some(page);
                self.hint.qr.is_some()
            }
            Err(e) => {
                crate::log!("hint page: could not serve it: {e}");
                false
            }
        }
    }

    /// A on a hint row: the phone's page served and its QR code shown, or the AI asked; either
    /// refused where it cannot ask. The page it opens, if one.
    pub(crate) fn choose_hint_row(&mut self, row: PauseRow) -> Option<PausePage> {
        match row {
            PauseRow::HintPhone if self.phone_reachable() && self.open_phone_page() => {
                Some(PausePage::HintPhone)
            }
            PauseRow::HintAi if self.hint_provider().is_some() => {
                self.ask_ai();
                Some(PausePage::HintAnswer)
            }
            PauseRow::HintLast => {
                let (provider, text) = self.hint.last.clone()?;
                self.hint.scroll = 0;
                // a question still out goes on being asked: its answer takes the last one's place
                if !matches!(self.hint.answer, Answer::Asking(..)) {
                    self.hint.answer = Answer::Answered(provider, text);
                }
                Some(PausePage::HintAnswer)
            }
            _ => {
                self.refuse();
                None
            }
        }
    }

    /// Sends the question, with the screen as a picture, to the service Settings picked, on a
    /// thread of its own: asked anew each time, but for one still out, which is shown.
    fn ask_ai(&mut self) {
        self.hint.scroll = 0;
        if matches!(self.hint.answer, Answer::Asking(..)) {
            return;
        }
        let (Some((provider, keyed)), Some(hint)) = (self.hint_provider(), self.hint().cloned())
        else {
            return;
        };
        let game = hint.game.clone();
        let snapshot = self.snapshot.as_ref().and_then(|s| s.detached());
        let asker = self.hint.asker.clone();
        let (tx, rx) = channel();
        let spawned = std::thread::Builder::new()
            .name("omega-ai-hint".into())
            .spawn(move || {
                let picture = provider
                    .sees_pictures()
                    .then(|| snapshot.and_then(|s| s.thumb()))
                    .flatten();
                let ask = Ask {
                    provider,
                    key: keyed.key,
                    model: keyed.model,
                    question: hint.question(picture.is_some()),
                    picture,
                };
                let _ = tx.send(asker(&ask));
            });
        self.hint.answer = match spawned {
            Ok(_) => Answer::Asking(provider, game, rx),
            Err(e) => Answer::Failed(provider, format!("No thread to ask on: {e}")),
        };
    }

    /// An answer come back, taken in each frame while it is asked.
    pub(crate) fn tick_hint(&mut self) {
        self.tick_key_page();
        let Answer::Asking(provider, game, rx) = &self.hint.answer else {
            return;
        };
        let (provider, game) = (*provider, game.clone());
        self.hint.answer = match rx.try_recv() {
            Ok(Ok(text)) => {
                self.keep_last_answer(&game, provider, &text);
                Answer::Answered(provider, text)
            }
            Ok(Err(why)) => {
                crate::log!("ai hint: {}: {why}", provider.name());
                Answer::Failed(provider, why)
            }
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                Answer::Failed(provider, "The question was lost".to_string())
            }
        };
    }

    /// An answer come back kept as `game`'s last, in place of the one before, on the card too:
    /// shown as Last Answer while that game is the one GAME HINT is open for.
    fn keep_last_answer(&mut self, game: &str, provider: Provider, text: &str) {
        if let Some(root) = self.root.as_deref() {
            if let Err(e) = crate::hint_ai::keep_last_answer(root, game, provider, text) {
                crate::log!("ai hint: could not keep the answer: {e}");
            }
        }
        if self.hint.hint.as_ref().is_some_and(|h| h.game == game) {
            self.hint.last = Some((provider, text.to_string()));
        }
    }

    /// What AI HINT says: the answer, or how the asking stands.
    pub fn hint_answer_text(&self) -> String {
        match &self.hint.answer {
            Answer::None => String::new(),
            Answer::Asking(p, ..) => format!("Asking {}...", p.name()),
            Answer::Answered(_, text) => text.clone(),
            Answer::Failed(p, why) => format!("{} could not answer: {why}", p.name()),
        }
    }

    /// The menu closed: the hint is read afresh next time and the phone's page stops. A
    /// question still out goes on being asked, its answer kept as Last Answer when it comes.
    pub(crate) fn forget_hint(&mut self) {
        self.hint.hint = None;
        self.hint.qr = None;
        self.hint.page = None;
        if !matches!(self.hint.answer, Answer::Asking(..)) {
            self.hint.answer = Answer::None;
        }
        self.hint.last = None;
        self.hint.scroll = 0;
    }

    /// Up and Down on AI HINT scroll its answer, `lines` long as the panel wraps it.
    pub(crate) fn scroll_hint(&mut self, action: Action, lines: usize) {
        let last = lines.saturating_sub(ANSWER_LINES);
        match action {
            Action::GbaDown(Btn::Up) => self.hint.scroll = self.hint.scroll.saturating_sub(1),
            Action::GbaDown(Btn::Down) => self.hint.scroll = (self.hint.scroll + 1).min(last),
            _ => {}
        }
    }
}
