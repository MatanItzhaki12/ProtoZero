//! Settings › Gameplay › Game Hints: the AI service the in-game menu's Game Hint asks on the
//! handheld, its API key and model, kept in `Config/ai_keys.ini`, a reminder that Gemini's API
//! has a free tier.
//!
//! A on API Key, on the Wi-Fi, opens PASTE KEY: a QR code for a page the handheld serves, where
//! the key is pasted on a phone (hint_key_page.rs). Off the Wi-Fi it opens the keyboard, which
//! takes a key as long as any service's. The file can be written from a computer too:
//! `gemini_key = ...`, `claude_key = ...` and so on, by the names [`Provider::key`] gives.

use omega_input::Btn;

use crate::app::{App, Phase};
use crate::hint::Qr;
use crate::hint_ai::Provider;
use crate::hint_key_page::KeyPage;
use crate::nav::Dir;
use crate::options::{OptionRow, OptionsPage, OptionsScreen, Step};

/// The choice after `at` in `all`, or before it, round from one end to the other: from none
/// of them, the first or the last.
pub(crate) fn stepped<T: Copy + PartialEq>(all: &[T], at: Option<T>, right: bool) -> T {
    let n = all.len();
    let to = match (all.iter().position(|c| Some(*c) == at), right) {
        (Some(i), true) => (i + 1) % n,
        (Some(i), false) => (i + n - 1) % n,
        (None, true) => 0,
        (None, false) => n - 1,
    };
    all[to]
}

impl App {
    /// The service picked, keyed or not.
    fn hint_ai_picked(&self) -> Option<Provider> {
        Provider::of(&self.state.hint_ai)
    }

    /// What a Game Hints row is set to.
    pub(crate) fn hints_text(&self, row: OptionRow) -> String {
        let keyed = |p: Provider| {
            self.root
                .as_deref()
                .map(|root| crate::hint_ai::keyed(root, p))
                .unwrap_or_default()
        };
        match row {
            OptionRow::HintAi => self
                .hint_ai_picked()
                .map_or("OFF", Provider::word)
                .to_string(),
            // what A does: a key saved is changed, none is added
            OptionRow::HintKey => match self.hint_ai_picked() {
                Some(p) if !keyed(p).key.is_empty() => "CHANGE".to_string(),
                Some(_) => "ADD".to_string(),
                None => String::new(),
            },
            OptionRow::HintModel => match self.hint_ai_picked() {
                Some(p) => match keyed(p).model {
                    m if m.is_empty() => p.default_model().to_string(),
                    m => m,
                },
                None => String::new(),
            },
            OptionRow::HintFree => "GEMINI".to_string(),
            _ => String::new(),
        }
    }

    /// What a Game Hints row's note says: that a key is saved, or where the picked service's
    /// keys are made.
    pub(crate) fn hints_note(&self, row: OptionRow) -> Option<String> {
        let picked = self.hint_ai_picked();
        let saved = picked.is_some_and(|p| {
            self.root
                .as_deref()
                .is_some_and(|root| !crate::hint_ai::keyed(root, p).key.is_empty())
        });
        Some(match row {
            OptionRow::HintKey if saved => "Key saved: A changes it".to_string(),
            OptionRow::HintKey => match picked {
                Some(Provider::Gemini) => format!("Free key at {}", Provider::Gemini.keys_at()),
                Some(p) => format!("Make a key at {}", p.keys_at()),
                None => "Pick an AI above first".to_string(),
            },
            OptionRow::HintModel => match picked {
                Some(_) => "A names another model".to_string(),
                None => "Pick an AI above first".to_string(),
            },
            _ => return None,
        })
    }

    /// The keys a Game Hints row has beyond A, for the bar: Y CLEAR on a key saved, and Y
    /// DEFAULT on a model named in place of the service's own.
    pub(crate) fn hints_hints(&self, row: OptionRow) -> Vec<omega_ui::kit::bar::Hint<'static>> {
        let kept = match (self.hint_ai_picked(), self.root.as_deref()) {
            (Some(p), Some(root)) => crate::hint_ai::keyed(root, p),
            _ => return Vec::new(),
        };
        match row {
            OptionRow::HintKey if !kept.key.is_empty() => vec![crate::screens::bar::CLEAR],
            OptionRow::HintModel if !kept.model.is_empty() => vec![crate::screens::bar::DEFAULT],
            _ => Vec::new(),
        }
    }

    /// Left or Right on a Game Hints row: the service or the chat app stepped on.
    pub(crate) fn change_hint_option(&mut self, row: OptionRow, right: bool) {
        match row {
            OptionRow::HintAi => {
                // off, then each service
                let all: Vec<Option<Provider>> = std::iter::once(None)
                    .chain(Provider::ALL.map(Some))
                    .collect();
                let to = stepped(&all, Some(self.hint_ai_picked()), right);
                self.state.hint_ai = to.map_or("", Provider::key).to_string();
            }
            _ => return,
        }
        self.persist();
    }

    /// A or Y on a Game Hints row: the keyboard for the key or the model, either cleared, or
    /// Gemini picked from the free tier's row. `false` for a press it does not take.
    pub(crate) fn hints_press(&mut self, row: OptionRow, btn: Btn) -> bool {
        let picked = self.hint_ai_picked();
        let Some(root) = self.root.clone() else {
            return false;
        };
        match (row, btn, picked) {
            (OptionRow::HintFree, Btn::A, _) => {
                self.state.hint_ai = Provider::Gemini.key().to_string();
                self.persist();
            }
            (OptionRow::HintKey | OptionRow::HintModel, Btn::A | Btn::Y, None) => self.refuse(),
            (OptionRow::HintKey, Btn::A, Some(p)) => {
                if !(self.phone_reachable() && self.open_key_page(p)) {
                    let key = crate::hint_ai::keyed(&root, p).key;
                    self.open_typing_for(Step::AiKey, key, p.name());
                }
            }
            (OptionRow::HintModel, Btn::A, Some(p)) => {
                let model = crate::hint_ai::keyed(&root, p).model;
                self.open_typing_for(Step::AiModel, model, p.name());
            }
            (OptionRow::HintKey, Btn::Y, Some(p)) => self.keep_hint(p, "key", ""),
            (OptionRow::HintModel, Btn::Y, Some(p)) => self.keep_hint(p, "model", ""),
            _ => return false,
        }
        true
    }

    /// The key or the model typed, kept for the service picked.
    pub(crate) fn hint_typed(&mut self, step: Step, typed: &str) {
        let Some(p) = self.hint_ai_picked() else {
            return;
        };
        let what = match step {
            Step::AiKey => "key",
            _ => "model",
        };
        self.keep_hint(p, what, typed);
    }

    /// PASTE KEY opened over GAME HINTS, its page served for `provider`'s key: false where it
    /// cannot be served.
    fn open_key_page(&mut self, provider: Provider) -> bool {
        let (Some(root), Some(ip)) = (
            self.root.clone(),
            self.hint.address.or_else(crate::hint_phone::lan_address),
        ) else {
            return false;
        };
        let model = crate::hint_ai::keyed(&root, provider).model;
        let page = match KeyPage::open(ip, provider, &model) {
            Ok(page) => page,
            Err(e) => {
                crate::log!("ai hint: could not serve the key page: {e}");
                return false;
            }
        };
        let Some(qr) = Qr::of(page.url()) else {
            return false;
        };
        self.hint.key_qr = Some(qr);
        self.hint.key_page = Some(page);
        self.go(
            Phase::Options(OptionsScreen::new(OptionsPage::HintKey)),
            Dir::Deeper,
        );
        true
    }

    /// PASTE KEY's QR code, while its page is served.
    pub(crate) fn hint_key_qr(&self) -> Option<&Qr> {
        self.hint.key_qr.as_ref()
    }

    /// PASTE KEY's note: what to do with the code.
    pub(crate) fn hint_key_note(&self) -> String {
        match &self.hint.key_page {
            Some(page) => format!("Scan it to paste your {} key", page.provider.name()),
            None => String::new(),
        }
    }

    /// The address PASTE KEY's QR code holds, while its page is served.
    pub fn key_page_url(&self) -> Option<&str> {
        self.hint.key_page.as_ref().map(KeyPage::url)
    }

    /// Each frame: the key a phone saved is kept, and PASTE KEY goes back to GAME HINTS on API
    /// Key; PASTE KEY left, its page stops.
    pub(crate) fn tick_key_page(&mut self) {
        let Some(page) = &self.hint.key_page else {
            return;
        };
        let open = matches!(&self.phase, Phase::Options(s) if s.page == OptionsPage::HintKey);
        let saved = match open {
            true => page.take(),
            false => None,
        };
        if open && saved.is_none() {
            return;
        }
        let provider = page.provider;
        self.hint.key_page = None;
        self.hint.key_qr = None;
        let Some(saved) = saved else {
            return;
        };
        self.keep_hint(provider, "key", &saved.key);
        self.keep_hint(provider, "model", &saved.model);
        self.go(
            Phase::Options(OptionsScreen {
                row: OptionRow::HintKey,
                ..OptionsScreen::new(OptionsPage::Hints)
            }),
            Dir::Back,
        );
    }

    fn keep_hint(&mut self, provider: Provider, what: &str, value: &str) {
        let Some(root) = self.root.clone() else {
            return;
        };
        if let Err(e) = crate::hint_ai::keep(&root, provider, what, value) {
            crate::log!("ai hint: could not keep the {what}: {e}");
            self.refuse();
        }
    }
}
