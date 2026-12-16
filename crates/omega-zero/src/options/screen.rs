//! The Settings panel as a screen: its view, the rows in sight and the note under them, the
//! buttons taken on it, and the panel drawn.

use super::*;

impl App {
    /// What the open panel shows.
    pub fn options_view(&self) -> Option<OptionsView> {
        let Phase::Options(screen) = &self.phase else {
            return None;
        };
        if screen.typing.is_some() {
            return None;
        }
        let rows = self.page_rows(screen.page);
        let lit = rows.iter().position(|r| *r == screen.row).unwrap_or(0);
        // a long list shows the rows round the lit one
        let first = lit
            .saturating_sub(VIEW_ROWS - 1)
            .min(rows.len().saturating_sub(VIEW_ROWS));
        let row = rows.get(lit).copied().unwrap_or(screen.row);
        let setup_note = self.setup_note(screen.page, row);
        let shown = rows.iter().skip(first).take(VIEW_ROWS);
        Some(OptionsView {
            dim: shown.filter(|r| self.backup_dim(**r)).copied().collect(),
            title: screen.page.title(),
            lines: rows
                .iter()
                .skip(first)
                .take(VIEW_ROWS)
                .map(|r| (*r, self.option_label(*r), self.option_text(*r)))
                .collect(),
            lit: lit - first,
            above: first > 0,
            below: first + VIEW_ROWS < rows.len(),
            qr: match screen.page {
                OptionsPage::HintKey => self.hint_key_qr().cloned(),
                OptionsPage::SetupPhone => self.setup_qr().cloned(),
                _ => None,
            },
            web: match screen.page {
                OptionsPage::HintKey => self
                    .key_page_url()
                    .map(|url| crate::pause_menu::web_line(crate::hint_phone::typed(url))),
                OptionsPage::SetupPhone => self.setup_typed().map(crate::pause_menu::web_line),
                _ => None,
            },
            note: match row {
                // a question up says what answering yes means
                _ if self.asking().is_some() => {
                    self.asking().map_or("", |ask| ask.detail()).to_string()
                }
                _ if screen.page == OptionsPage::HintKey => self.hint_key_note(),
                _ if setup_note.is_some() => setup_note.unwrap_or_default(),
                OptionRow::Account => self.achievements_note(),
                OptionRow::SetupSignIn => match &self.cheevos.refused {
                    Some(why) => why.clone(),
                    None => row.note().to_string(),
                },
                row => self
                    .backup_note(row)
                    .or_else(|| self.saves_note(row))
                    .or_else(|| self.hints_note(row))
                    .unwrap_or_else(|| row.note().to_string()),
            },
        })
    }

    pub(crate) fn options_input(&mut self, action: Action) {
        let Phase::Options(screen) = &mut self.phase else {
            return;
        };
        if screen.typing.is_some() {
            return self.sign_in_input(action);
        }
        let page = screen.page;
        // a heading is passed over: the cursor stands only on rows that do something
        let rows: Vec<OptionRow> = self
            .page_rows(page)
            .into_iter()
            .filter(|r| !r.heading() && !r.shown_only())
            .collect();
        let Phase::Options(screen) = &mut self.phase else {
            return;
        };
        // a row gone from a list that changed: the cursor is on its first
        if !rows.contains(&screen.row) {
            screen.row = rows.first().copied().unwrap_or(screen.row);
        }
        let row = screen.row;
        match action {
            // PASTE KEY has no rows: B alone does anything, and goes back
            _ if page == OptionsPage::HintKey
                && !matches!(action, Action::GbaDown(Btn::B) | Action::QuickMenu) => {}
            Action::GbaDown(Btn::Up) if !rows.is_empty() => screen.row = step(&rows, row, false),
            Action::GbaDown(Btn::Down) if !rows.is_empty() => screen.row = step(&rows, row, true),
            _ if page.is_setup() => self.setup_press(row, action),
            Action::GbaDown(btn @ (Btn::A | Btn::X | Btn::Y)) if page.is_saves() => {
                self.saves_press(row, btn);
            }
            Action::GbaDown(Btn::A) if row == OptionRow::BackupUser => {
                self.open_typing(Step::BackupUser, self.state.backup_user.clone());
            }
            Action::GbaDown(Btn::A) if row == OptionRow::BackupPassword => {
                self.open_typing(Step::BackupPassword, self.state.backup_password.clone());
            }
            Action::GbaDown(Btn::A) if row == OptionRow::NasAddress => {
                self.open_typing(Step::NasAddress, self.state.backup_host.clone());
            }
            Action::GbaDown(Btn::A) if row == OptionRow::FolderNew => {
                self.open_typing(Step::NewFolder, String::new());
            }
            Action::GbaDown(Btn::A)
                if matches!(
                    row,
                    OptionRow::BackupOn
                        | OptionRow::BackupNas
                        | OptionRow::BackupFolder
                        | OptionRow::BackupNow
                        | OptionRow::BackupRestore
                        | OptionRow::RestoreItem(_)
                        | OptionRow::NasFound(_)
                        | OptionRow::FolderUse
                        | OptionRow::FolderItem(_)
                ) =>
            {
                self.backup_press(row);
            }
            Action::GbaDown(btn @ (Btn::A | Btn::Y))
                if page == OptionsPage::Hints && self.hints_press(row, btn) => {}
            Action::GbaDown(Btn::A) if row == OptionRow::FriendsOpen => self.toggle_friends(),
            Action::GbaDown(Btn::B) if page == OptionsPage::Folder && self.folder_back() => {}
            Action::GbaDown(Btn::A) if row == OptionRow::Account => self.open_sign_in(),
            Action::GbaDown(Btn::A) if row == OptionRow::OnlineName => self.open_online_name(),
            Action::GbaDown(Btn::A) if row == OptionRow::OnlinePlay => self.go(
                Phase::Options(OptionsScreen::new(OptionsPage::Online)),
                Dir::Deeper,
            ),
            Action::GbaDown(Btn::A) if row == OptionRow::GameHints => self.go(
                Phase::Options(OptionsScreen::new(OptionsPage::Hints)),
                Dir::Deeper,
            ),
            Action::GbaDown(Btn::A) if row == OptionRow::Sound => self.go(
                Phase::Options(OptionsScreen::new(OptionsPage::Sound)),
                Dir::Deeper,
            ),
            Action::GbaDown(Btn::A) if row == OptionRow::Theme => self.go(
                Phase::Background(crate::background_screen::BackgroundScreen::default()),
                Dir::Deeper,
            ),
            Action::GbaDown(Btn::A) if row == OptionRow::Labels => self.go(
                Phase::Labels(crate::label_screen::LabelsScreen::default()),
                Dir::Deeper,
            ),
            Action::GbaDown(Btn::A) if row == OptionRow::Emulators => {
                self.count_switched_games();
                self.go(
                    Phase::Options(OptionsScreen::new(OptionsPage::Emulators)),
                    Dir::Deeper,
                );
            }
            Action::GbaDown(Btn::A) => match row {
                OptionRow::Switched(platform) => self.unswitch_games(platform),
                row => self.change_option(row, true),
            },
            Action::GbaDown(Btn::Y) if row == OptionRow::Account && self.achievements_account() => {
                self.ask(Ask::SignOut);
            }
            Action::GbaDown(Btn::Left) => self.change_option(row, false),
            Action::GbaDown(Btn::Right) => self.change_option(row, true),
            // back to Bluetooth, on the headphones
            Action::GbaDown(Btn::B) | Action::QuickMenu if page == OptionsPage::Headphones => {
                let screen = match self.phones.link() {
                    Some(link) => crate::bluetooth_screen::BluetoothScreen::on(&link.mac),
                    None => crate::bluetooth_screen::BluetoothScreen::default(),
                };
                self.go(Phase::Bluetooth(screen), Dir::Back);
            }
            Action::GbaDown(Btn::B) | Action::QuickMenu => match page.parent() {
                Some((parent, row)) => self.go(
                    Phase::Options(OptionsScreen {
                        row,
                        ..OptionsScreen::new(parent)
                    }),
                    Dir::Back,
                ),
                None => self.go(
                    Phase::Settings {
                        row: page.settings_row(),
                    },
                    Dir::Back,
                ),
            },
            _ => {}
        }
    }

    /// The keys the panel's lit row has beyond A, for the bar: Y SIGN OUT on Account once
    /// signed in, X and Y on a save, a backup or a state in Saves, Y on Game Hints' key and
    /// model.
    pub(crate) fn options_hints(&self, screen: &OptionsScreen) -> Vec<Hint<'static>> {
        match screen.row {
            OptionRow::Account if self.achievements_account() => {
                vec![crate::screens::bar::SIGN_OUT]
            }
            row if screen.page.is_saves() => self.saves_hints(row),
            row if screen.page == OptionsPage::Hints => self.hints_hints(row),
            _ => Vec::new(),
        }
    }

    pub fn set_options_panel(&mut self, title: &'static str, panel: Lone) {
        match self.options_panels.iter_mut().find(|(t, _)| *t == title) {
            Some((_, kept)) => *kept = panel,
            None => self.options_panels.push((title, panel)),
        }
    }

    /// `page`'s panel, as it was last baked: the one leaving a slide keeps its own face.
    pub(crate) fn draw_options(&self, page: OptionsPage, out: &mut Vec<Draw>) {
        let title = page.title();
        if let Some((_, panel)) = self.options_panels.iter().find(|(t, _)| *t == title) {
            panel.draw(out);
        }
    }
}
