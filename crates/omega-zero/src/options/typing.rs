//! The keyboard opened from a row: a name, a passphrase or an API key typed, and the
//! RetroAchievements sign-in's two steps.

use super::*;

impl App {
    /// The keyboard slides in over the panel for `step`, `text` already typed.
    pub(crate) fn open_typing(&mut self, step: Step, text: String) {
        self.open_typing_for(step, text, "");
    }

    /// As [`App::open_typing`], for `who`: the service a key is for. A key takes as many
    /// characters as the longest service's.
    pub(crate) fn open_typing_for(&mut self, step: Step, text: String, who: &str) {
        let Phase::Options(screen) = &mut self.phase else {
            return;
        };
        let before = Phase::Options(screen.clone());
        let limit = match step {
            Step::AiKey | Step::AiModel => omega_ui::LONG_TEXT,
            _ => omega_ui::MAX_TEXT,
        };
        screen.typing = Some(SignIn {
            step,
            user: who.to_string(),
            keys: Keyboard {
                text,
                limit,
                ..Keyboard::default()
            },
        });
        self.slide_from(before, Dir::Deeper);
    }

    /// A on Name: the keyboard slides in over the panel, the name rooms show already typed.
    pub(crate) fn open_online_name(&mut self) {
        let name = self.online_name();
        let Phase::Options(screen) = &mut self.phase else {
            return;
        };
        let before = Phase::Options(screen.clone());
        screen.typing = Some(SignIn {
            step: Step::OnlineName,
            user: String::new(),
            keys: Keyboard {
                text: name,
                ..Keyboard::default()
            },
        });
        self.slide_from(before, Dir::Deeper);
    }

    /// A on Account: the keyboard slides in over the panel, asking for the user name, the one
    /// signed in as already typed.
    pub(crate) fn open_sign_in(&mut self) {
        let user = self
            .root
            .as_deref()
            .and_then(crate::achievements::Account::load)
            .map(|a| a.user)
            .unwrap_or_default();
        let Phase::Options(screen) = &mut self.phase else {
            return;
        };
        let before = Phase::Options(screen.clone());
        screen.typing = Some(SignIn {
            step: Step::User,
            user: String::new(),
            keys: Keyboard {
                text: user,
                ..Keyboard::default()
            },
        });
        self.slide_from(before, Dir::Deeper);
    }

    /// A key on the keyboard: the user name, then the password, then signing in; B on an empty
    /// field, or MENU, puts the keyboard away.
    pub(super) fn sign_in_input(&mut self, action: Action) {
        let Phase::Options(screen) = &mut self.phase else {
            return;
        };
        let before = Phase::Options(screen.clone());
        let Some(t) = &mut screen.typing else {
            return;
        };
        match type_key(&mut t.keys, action) {
            Typed::Submit if !t.keys.text.is_empty() || t.step.may_be_empty() => {}
            Typed::Cancel => {
                screen.typing = None;
                return self.slide_from(before, Dir::Back);
            }
            _ => return,
        }
        let typed = std::mem::take(&mut t.keys.text);
        match t.step {
            step @ (Step::BackupUser
            | Step::BackupPassword
            | Step::NasAddress
            | Step::NewFolder) => {
                screen.typing = None;
                self.slide_from(before, Dir::Back);
                self.backup_typed(step, &typed);
            }
            Step::OnlineName => {
                screen.typing = None;
                self.slide_from(before, Dir::Back);
                self.state.online_name = omega_store::online_name(&typed);
                self.persist();
            }
            Step::SearchGames => {
                screen.typing = None;
                self.slide_from(before, Dir::Back);
                self.search_typed(&typed);
            }
            Step::RenameBackup => {
                screen.typing = None;
                self.slide_from(before, Dir::Back);
                self.rename_typed(&typed);
            }
            step @ (Step::AiKey | Step::AiModel) => {
                screen.typing = None;
                self.slide_from(before, Dir::Back);
                self.hint_typed(step, &typed);
            }
            Step::ScraperUser => {
                t.step = Step::ScraperPassword;
                t.user = typed;
                t.keys = Keyboard::default();
            }
            Step::ScraperPassword => {
                let user = std::mem::take(&mut t.user);
                screen.typing = None;
                self.slide_from(before, Dir::Back);
                self.check_scraper(user, typed);
            }
            // from the user name to the password the keyboard stays where it is
            Step::User => {
                t.step = Step::Password;
                t.user = typed;
                t.keys = Keyboard::default();
            }
            Step::Password => {
                let user = std::mem::take(&mut t.user);
                screen.typing = None;
                self.slide_from(before, Dir::Back);
                self.sign_in_achievements(&user, &typed);
            }
        }
    }
}
