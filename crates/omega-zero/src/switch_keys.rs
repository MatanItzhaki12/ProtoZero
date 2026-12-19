//! ADD PROD.KEYS: Switch Local's rooms are made with keys from the player's own Switch, which
//! Proto-Zero never carries. When a link fails for want of them, the link screen says so and A
//! ADD FILE opens this page over the game: the setup's page (setup_web/) served again, its QR
//! code for a phone and its address for a computer's browser, as first boot's PHONE OR COMPUTER
//! has them. The page puts a `prod.keys` sent to it in BIOS/ and checks it holds what Switch
//! Local needs; the note says once it has, and B goes back to the link screen to link again.
//! The page stops when this one is left.

use std::sync::Arc;

use crate::app::App;
use crate::hint::Qr;
use crate::link_start::SWITCH_KEYS;
use crate::pause_menu::{PauseMenu, PausePage, PauseRow, MENU_REVEAL_MS};
use crate::setup_web::{Options, SetupWeb, WebEvent};

impl App {
    /// A ADD FILE on the link screen: the link screen gives way to ADD PROD.KEYS, the page
    /// served where the handheld is on a Wi-Fi.
    pub(crate) fn open_keys_page(&mut self) {
        self.close_game_menu();
        self.setup.keys_said = None;
        self.serve_keys_page();
        self.pause_menu = Some(PauseMenu {
            page: PausePage::Keys,
            row: PauseRow::Resume,
            // straight up, as the link screen it takes the place of was
            opened: self.now().saturating_sub(MENU_REVEAL_MS),
        });
    }

    fn serve_keys_page(&mut self) {
        if !self.online() {
            self.setup.keys_said = Some("Join a Wi-Fi network first: MENU, Settings, Wi-Fi".into());
            return;
        }
        let (Some(root), Some(ip)) = (
            self.root.clone(),
            self.setup.address.or_else(crate::web_server::lan_address),
        ) else {
            self.setup.keys_said = Some("No address on this Wi-Fi to serve the page at".into());
            return;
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
                crate::log!("switch keys: could not serve the page: {e}");
                self.setup.keys_said = Some("The page could not be served".into());
                return;
            }
        };
        let Some(qr) = Qr::of(web.url()) else {
            self.setup.keys_said = Some("The page could not be served".into());
            return;
        };
        self.setup.keys_qr = Some(qr);
        self.setup.keys_web = Some(web);
        self.setup.keys_arrived = 0;
        self.setup.keys_ok = false;
    }

    /// B on ADD PROD.KEYS, or the page's "I'm done": the page stops and the link screen comes
    /// back, Switch still picked.
    pub(crate) fn leave_keys_page(&mut self) {
        self.setup.keys_web = None;
        self.setup.keys_qr = None;
        self.setup.keys_said = None;
        self.close_pause_menu();
        self.open_game_menu();
    }

    /// The address ADD PROD.KEYS's QR code holds, while its page is served.
    pub fn keys_url(&self) -> Option<String> {
        self.setup.keys_web.as_ref().map(|w| w.url().to_string())
    }

    /// The card holds a `prod.keys` with the keys Switch Local needs.
    pub fn switch_keys_ready(&self) -> bool {
        let Some(root) = &self.root else {
            return false;
        };
        omega_switch::Keys::load(&crate::root::bios_dir(root).join(SWITCH_KEYS)).is_ok()
    }

    /// ADD PROD.KEYS's note: why there is no code, a file on its way, the keys in place, or how
    /// to send them.
    pub(crate) fn keys_note(&self) -> String {
        if let Some(said) = &self.setup.keys_said {
            return said.clone();
        }
        let Some(web) = &self.setup.keys_web else {
            return String::new();
        };
        if !web.running() {
            return "The page stopped after a while unused: B, then A ADD FILE again".into();
        }
        if web.knocking() {
            return "Another device asks in: Y lets it in".into();
        }
        if web.uploading() {
            return "A file is on its way".into();
        }
        if self.setup.keys_ok {
            return "prod.keys is in place: B, then LINK again".into();
        }
        "Send prod.keys from your own Switch: scan it on this Wi-Fi".into()
    }

    /// Y on ADD PROD.KEYS: the device the page turned away is let in.
    pub(crate) fn admit_keys_device(&mut self) {
        let admitted = self.setup.keys_web.as_ref().is_some_and(SetupWeb::admit);
        if !admitted {
            self.refuse();
        }
    }

    /// Each frame: what the page did acted on while ADD PROD.KEYS shows, and the page stopped
    /// once it is gone.
    pub(crate) fn tick_keys_page(&mut self) {
        let Some(web) = &self.setup.keys_web else {
            return;
        };
        let shown = self.pause_menu.is_some_and(|m| m.page == PausePage::Keys);
        if !shown {
            self.setup.keys_web = None;
            self.setup.keys_qr = None;
            return;
        }
        let arrived = web.progress().arrived;
        let events = web.take();
        if arrived != self.setup.keys_arrived {
            self.setup.keys_arrived = arrived;
            self.setup.keys_ok = self.switch_keys_ready();
        }
        for event in events {
            match event {
                WebEvent::Done => return self.leave_keys_page(),
                event => self.take_web_event(event),
            }
        }
    }
}
