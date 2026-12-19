//! The setup's PHONE OR COMPUTER: the QR code for the setup's page (setup_web/) and the address
//! to type into a computer's browser, both on one panel, with what the page has sent under them
//! and Done. Y lets in a second device the page turned away. The page stops when the panel is
//! left, and leaving with a file on its way asks first: the next press leaves.
//!
//! What the page does the handheld follows here: an account it signed in with is used at once,
//! an AI key picked for Game Hint, and its "I'm done" leaves the panel as Done does.

use std::sync::Arc;

use crate::app::{App, Phase};
use crate::hint::Qr;
use crate::nav::Dir;
use crate::options::{OptionRow, OptionsPage};
use crate::setup_web::{Options, SetupWeb, WebEvent};

/// The most of a file's name the row of the one on its way shows.
const NAME_CHARS: usize = 22;

impl App {
    /// On a Phone or Computer: the setup's page served, and PHONE OR COMPUTER shows its code.
    pub(crate) fn open_setup_phone(&mut self) {
        if !self.online() {
            return self.setup_refused("Join a Wi-Fi network first: Settings, then Network");
        }
        let (Some(root), Some(ip)) = (
            self.root.clone(),
            self.setup.address.or_else(crate::web_server::lan_address),
        ) else {
            return self.setup_refused("No address on this Wi-Fi to serve the page at");
        };
        let options = Options {
            root,
            open_wifi: self.wifi_open(),
            checks: self.setup_checks(),
            free: Arc::new(|root: &std::path::Path| {
                crate::save_manager::card_space(root).map(|(free, _)| free)
            }),
        };
        let web = match SetupWeb::open(ip, options) {
            Ok(web) => web,
            Err(e) => {
                crate::log!("setup: could not serve the page: {e}");
                return self.setup_refused("The page could not be served");
            }
        };
        let Some(qr) = Qr::of(web.url()) else {
            return self.setup_refused("The page could not be served");
        };
        self.setup.qr = Some(qr);
        self.setup.web = Some(web);
        self.setup.leaving = false;
        self.setup.said = None;
        self.open_setup(OptionsPage::SetupPhone);
    }

    /// The Wi-Fi joined asks no passphrase: anyone near can read what is sent over it.
    pub fn wifi_open(&self) -> bool {
        self.wifi.status().key_mgmt.as_deref() == Some("NONE")
    }

    /// PHONE OR COMPUTER's QR code, while the setup's page is served.
    pub(crate) fn setup_qr(&self) -> Option<&Qr> {
        self.setup.qr.as_ref()
    }

    /// The address a computer's browser takes, while the setup's page is served.
    pub fn setup_typed(&self) -> Option<&str> {
        self.setup.web.as_ref().map(SetupWeb::typed)
    }

    /// The address the QR code holds, while the setup's page is served.
    pub fn setup_url(&self) -> Option<&str> {
        self.setup.web.as_ref().map(SetupWeb::url)
    }

    /// A file is on its way to the card from the setup's page.
    pub fn setup_uploading(&self) -> bool {
        self.setup.web.as_ref().is_some_and(SetupWeb::uploading)
    }

    /// Y on PHONE OR COMPUTER: the device the page turned away is let in.
    pub(crate) fn admit_device(&mut self) {
        let admitted = self.setup.web.as_ref().is_some_and(SetupWeb::admit);
        if !admitted {
            self.refuse();
        }
    }

    /// The name of the row of the file on its way: the file's, cut short.
    pub fn setup_label(&self) -> String {
        let sending = self
            .setup
            .web
            .as_ref()
            .and_then(|w| w.progress().sending)
            .filter(|s| s.got < s.size);
        match sending {
            Some(s) if s.name.chars().count() > NAME_CHARS => {
                let mut cut: String = s.name.chars().take(NAME_CHARS - 1).collect();
                cut.push('…');
                cut
            }
            Some(s) => s.name,
            None => "Nothing on its way".to_string(),
        }
    }

    /// What the setup's own rows say on their right.
    pub(crate) fn setup_text(&self, row: OptionRow) -> String {
        let progress = self.setup.web.as_ref().map(SetupWeb::progress);
        match row {
            OptionRow::SetupArrived => match progress.map_or(0, |p| p.arrived) {
                0 => "NONE YET".to_string(),
                1 => "1 FILE".to_string(),
                n => format!("{n} FILES"),
            },
            OptionRow::SetupSending => match progress.and_then(|p| p.sending) {
                Some(s) if s.got < s.size && s.size > 0 => {
                    format!("{}%", s.got.saturating_mul(100) / s.size)
                }
                _ => String::new(),
            },
            OptionRow::SetupScraperSignIn if self.setup.scraper.is_some() => "CHECKING".to_string(),
            _ => String::new(),
        }
    }

    /// A step's note where it says more than its row's: why it refused, who is waiting to be
    /// let in, or that a file is on its way.
    pub(crate) fn setup_note(&self, page: OptionsPage, row: OptionRow) -> Option<String> {
        if !page.is_setup() {
            return None;
        }
        if let Some(said) = &self.setup.said {
            return Some(said.clone());
        }
        match (page, row) {
            (OptionsPage::SetupPhone, _) if self.setup.leaving => {
                Some("A file is on its way: A again stops it".into())
            }
            (OptionsPage::SetupPhone, _)
                if self.setup.web.as_ref().is_some_and(|w| !w.running()) =>
            {
                Some("The page stopped after a while unused".into())
            }
            (OptionsPage::SetupPhone, _)
                if self.setup.web.as_ref().is_some_and(SetupWeb::knocking) =>
            {
                Some("Another device asks in: Y lets it in".into())
            }
            (OptionsPage::SetupScraper, _) if self.setup.scraper.is_some() => {
                Some("Checking with ScreenScraper".into())
            }
            (OptionsPage::SetupHow, OptionRow::SetupSkip) => Some(
                match self.setup.from_settings {
                    true => "Back to Settings",
                    false => "Settings' Set Up offers this again",
                }
                .into(),
            ),
            (OptionsPage::SetupScraper | OptionsPage::SetupCheevos, OptionRow::SetupSkip) => {
                Some("Settings can sign in later".into())
            }
            _ => None,
        }
    }

    /// Done on PHONE OR COMPUTER, or B from Settings: asked about first with a file on its way;
    /// then the page stops, and B goes back to HOW TO CONTINUE, Done on.
    pub(crate) fn leave_setup_phone(&mut self, back: bool) {
        if self.setup_uploading() && !self.setup.leaving {
            self.setup.leaving = true;
            return;
        }
        self.setup.web = None;
        self.setup.qr = None;
        self.setup.leaving = false;
        match back {
            true => self.open_setup_on(OptionsPage::SetupHow, OptionRow::SetupPhone, Dir::Back),
            false => self.end_setup_ways(),
        }
    }

    /// Each frame while the setup's page is served: what it did acted on while its panel shows,
    /// and the page stopped once the panel is gone, unless the lid is only shut on it.
    pub(crate) fn tick_setup_web(&mut self) {
        let Some(web) = &self.setup.web else {
            return;
        };
        let shown = matches!(&self.phase, Phase::Options(s) if s.page == OptionsPage::SetupPhone);
        let dozing = matches!(self.phase, Phase::Doze { .. }) && self.setup.dozed_on.is_some();
        if !shown {
            if !dozing {
                self.setup.web = None;
                self.setup.qr = None;
            }
            return;
        }
        let settled = !web.uploading();
        let events = web.take();
        if settled {
            self.setup.leaving = false;
        }
        for event in events {
            self.take_web_event(event);
        }
    }

    pub(crate) fn take_web_event(&mut self, event: WebEvent) {
        match event {
            WebEvent::Done => {
                // the page asked before it said so
                self.setup.leaving = true;
                self.leave_setup_phone(false);
            }
            WebEvent::Cheevos(user) => {
                crate::log!("setup: signed in to RetroAchievements as {user}");
                omega_cheevos::logout();
                self.cheevos = Default::default();
                self.state.cheevos = true;
                self.persist();
                self.start_achievements();
            }
            WebEvent::Scraper(account) => {
                let root = self.root.clone();
                self.labels.sign_in(account, root.as_deref());
            }
            WebEvent::AiKey(provider) => {
                self.state.hint_ai = provider.key().to_string();
                self.persist();
            }
        }
    }
}
