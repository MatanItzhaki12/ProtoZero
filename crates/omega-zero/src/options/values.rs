//! What each Settings row reads, and Left and Right on it: the value shown beside a row, and
//! the setting stepped and kept.

use super::*;

impl App {
    /// What `row` is set to, as its panel prints it.
    pub fn option_text(&self, row: OptionRow) -> String {
        let s = &self.state;
        match row {
            OptionRow::ScreenFilter => QuickValue::filter(s.screen_filter).text().to_string(),
            OptionRow::ColourCorrection => QuickValue::flag(s.colour_correction).text().to_string(),
            OptionRow::Brightness => s.brightness.to_string(),
            OptionRow::BlueLight => match s.blue_light {
                0 => "OFF".to_string(),
                n => n.to_string(),
            },
            OptionRow::FastForward => QuickValue::speed(s.ff_speed)
                .map(|v| v.text().to_string())
                .unwrap_or_default(),
            OptionRow::FastForwardSound => on_off(s.ff_sound),
            OptionRow::Rumble => on_off(s.rumble),
            OptionRow::LoadOnInsert => on_off(s.auto_load),
            OptionRow::SaveOnEject => on_off(s.eject_save),
            OptionRow::Rewind => on_off(s.rewind),
            OptionRow::Turbo => on_off(s.turbo),
            OptionRow::RunAhead => on_off(s.run_ahead),
            OptionRow::Borders => on_off(s.borders),
            OptionRow::Blending => match s.blending {
                Blending::Off => "OFF",
                Blending::Mix => "MIX",
                Blending::Ghosting => "GHOSTING",
            }
            .to_string(),
            OptionRow::Palette => s.gb_colors.label().to_uppercase(),
            OptionRow::Recents => if s.show_recents { "SHOW" } else { "HIDE" }.to_string(),
            OptionRow::ShelfSort => sort_word(s.shelf_by_play).to_string(),
            OptionRow::SavesSort => sort_word(s.saves_by_play).to_string(),
            OptionRow::Titles => if s.show_titles { "SHOW" } else { "HIDE" }.to_string(),
            OptionRow::Clock => if s.clock_24h { "24-HOUR" } else { "12-HOUR" }.to_string(),
            OptionRow::LidOff => format!("{} MIN", s.lid_off_min),
            OptionRow::BootAnimation => on_off(s.boot_animation),
            OptionRow::Sound | OptionRow::Theme | OptionRow::Labels => String::new(),
            OptionRow::MenuSounds => on_off(s.menu_sounds),
            OptionRow::SoundsVolume => format!("{} / {MENU_VOLUME_MAX}", s.menu_sounds_volume),
            OptionRow::MenuMusic => on_off(s.menu_music),
            OptionRow::MusicVolume => format!("{} / {MENU_VOLUME_MAX}", s.menu_music_volume),
            // a row that opens a panel shows only its ›
            OptionRow::Emulators => String::new(),
            OptionRow::DefaultCore(platform) => self.default_core(platform).name().to_uppercase(),
            OptionRow::Switched(platform) => match self.switched_games(platform) {
                0 => "NONE".to_string(),
                n => n.to_string(),
            },
            OptionRow::Cheevos => on_off(s.cheevos),
            OptionRow::Account => match &self.cheevos.signed_in {
                Some(name) => name.clone(),
                None => "SIGN IN".to_string(),
            },
            OptionRow::Hardcore => on_off(s.cheevos_hardcore),
            OptionRow::OnlinePlay => String::new(),
            OptionRow::OnlineName => self.online_name(),
            OptionRow::Relay => relay_word(s.relay).to_string(),
            OptionRow::PspScreen => self.psp_screen().word().to_string(),
            OptionRow::DsScreen => self.ds_screen().word_for(Platform::Nds).to_string(),
            OptionRow::NintendoDs | OptionRow::GameHints => String::new(),
            OptionRow::DsFulldex => on_off(s.ds_fulldex),
            OptionRow::DsLayout => self.ds_layout_default().word().to_string(),
            OptionRow::DsCursor => match self.ds_cursor_default() {
                crate::input::Stick::ToggleL2 => "PRESS L2",
                _ => "HOLD L2",
            }
            .to_string(),
            OptionRow::BackupOn
            | OptionRow::BackupNas
            | OptionRow::BackupUser
            | OptionRow::BackupPassword
            | OptionRow::BackupFolder
            | OptionRow::BackupNow
            | OptionRow::BackupRestore
            | OptionRow::RestoreItem(_)
            | OptionRow::NasFound(_)
            | OptionRow::NasAddress
            | OptionRow::FolderUse
            | OptionRow::FolderNew
            | OptionRow::FolderItem(_) => self.backup_text(row),
            OptionRow::SavesNas
            | OptionRow::SavesSearch
            | OptionRow::SavesAutoBackup
            | OptionRow::SavesBackUpAll
            | OptionRow::SavesCardSpace
            | OptionRow::CartEdit(_)
            | OptionRow::SavesSystem(_)
            | OptionRow::SavesGame(_)
            | OptionRow::SavesNoMatch
            | OptionRow::GameSaveMenu
            | OptionRow::GameStatesMenu
            | OptionRow::GameSave
            | OptionRow::GameBackUp
            | OptionRow::GameBackup(_)
            | OptionRow::GameState(_)
            | OptionRow::GameNoStates
            | OptionRow::GameBackupsHeading => self.saves_text(row),
            OptionRow::Hp(row) => self.headphones_value(row),
            OptionRow::FriendsOn => on_off(s.friends),
            OptionRow::FriendsOpen => "START+MENU".to_string(),
            OptionRow::HintAi | OptionRow::HintKey | OptionRow::HintModel | OptionRow::HintFree => {
                self.hints_text(row)
            }
            OptionRow::FriendCode => self.friend_code().unwrap_or("OFF").to_string(),
            OptionRow::FriendsOnline => on_off(s.friends_online),
            OptionRow::FriendsGame => on_off(s.friends_game),
            OptionRow::FriendToasts => on_off(s.friend_toasts),
            OptionRow::FriendAdd
            | OptionRow::FriendRequest(_)
            | OptionRow::Friend(_)
            | OptionRow::FriendAsked(_)
            | OptionRow::FriendJoin
            | OptionRow::FriendInvite
            | OptionRow::FriendPlay
            | OptionRow::FriendRemove => self.friends_value(row),
            OptionRow::SetupTime => "WAITING".to_string(),
            OptionRow::SetupSignIn if self.cheevos.signing_in => "SIGNING IN".to_string(),
            OptionRow::SetupSignIn | OptionRow::SetupSkip | OptionRow::SetupDone => String::new(),
            OptionRow::SetupPhone
            | OptionRow::SetupHandheld
            | OptionRow::SetupArrived
            | OptionRow::SetupSending
            | OptionRow::SetupWebDone
            | OptionRow::SetupScraperSignIn => self.setup_text(row),
        }
    }

    /// A row's name: its own, or a NAS's, a folder's or a friend's.
    pub fn option_label(&self, row: OptionRow) -> String {
        if row == OptionRow::SetupSending {
            return self.setup_label();
        }
        self.backup_label(row)
            .or_else(|| self.saves_label(row))
            .unwrap_or_else(|| self.friends_label(row))
    }

    /// The rows `page` shows now: its own, or what the NAS has.
    pub fn page_rows(&self, page: OptionsPage) -> Vec<OptionRow> {
        if page == OptionsPage::Headphones {
            return self
                .headphones_rows()
                .into_iter()
                .map(OptionRow::Hp)
                .collect();
        }
        self.backup_rows(page)
            .or_else(|| self.saves_rows(page))
            .unwrap_or_else(|| page.rows().to_vec())
    }

    /// Steps `row` on, or back, and keeps it; a change a game in play can take reaches it.
    pub(crate) fn change_option(&mut self, row: OptionRow, right: bool) {
        if let OptionRow::Hp(row) = row {
            return self.change_headphones(row, right);
        }
        match row {
            OptionRow::ScreenFilter => return self.step_filter(right),
            OptionRow::ColourCorrection => return self.toggle_colour_correction(),
            OptionRow::Brightness => return self.step_light(false, right),
            OptionRow::BlueLight => return self.step_light(true, right),
            _ => {}
        }
        let s = &mut self.state;
        match row {
            OptionRow::ScreenFilter
            | OptionRow::ColourCorrection
            | OptionRow::Brightness
            | OptionRow::BlueLight => return,
            OptionRow::FastForward => {
                let to = ff_next(s.ff_speed, right);
                if to == s.ff_speed {
                    return;
                }
                s.ff_speed = to;
            }
            OptionRow::FastForwardSound => s.ff_sound = !s.ff_sound,
            OptionRow::Rumble => s.rumble = !s.rumble,
            OptionRow::LoadOnInsert => s.auto_load = !s.auto_load,
            OptionRow::SaveOnEject => s.eject_save = !s.eject_save,
            OptionRow::Rewind => s.rewind = !s.rewind,
            OptionRow::DsFulldex => s.ds_fulldex = !s.ds_fulldex,
            OptionRow::Turbo => s.turbo = !s.turbo,
            OptionRow::RunAhead => s.run_ahead = !s.run_ahead,
            OptionRow::Borders => s.borders = !s.borders,
            OptionRow::Blending => {
                s.blending = step(&Blending::ALL, s.blending, right);
                self.queue_core_options();
            }
            OptionRow::Palette => {
                s.gb_colors = match right {
                    true => s.gb_colors.next(),
                    false => s.gb_colors.prev(),
                };
                self.queue_core_options();
            }
            OptionRow::Recents => {
                s.show_recents = !s.show_recents;
                self.refresh_recents();
            }
            OptionRow::ShelfSort => {
                s.shelf_by_play = !s.shelf_by_play;
                self.sort_shelves();
            }
            OptionRow::SavesSort => {
                s.saves_by_play = !s.saves_by_play;
                self.sort_saved_games();
            }
            OptionRow::Titles => s.show_titles = !s.show_titles,
            OptionRow::Clock => s.clock_24h = !s.clock_24h,
            OptionRow::BootAnimation => s.boot_animation = !s.boot_animation,
            OptionRow::MenuSounds => s.menu_sounds = !s.menu_sounds,
            OptionRow::SoundsVolume => {
                s.menu_sounds_volume = volume_step(s.menu_sounds_volume, right);
            }
            OptionRow::MenuMusic => s.menu_music = !s.menu_music,
            OptionRow::MusicVolume => s.menu_music_volume = volume_step(s.menu_music_volume, right),
            OptionRow::Cheevos => {
                s.cheevos = !s.cheevos;
                match s.cheevos {
                    true => self.start_achievements(),
                    false => self.stop_achievements(),
                }
            }
            // the keyboard signs in, not the arrows, and A opens the panel
            OptionRow::Account
            | OptionRow::Sound
            | OptionRow::Theme
            | OptionRow::Labels
            | OptionRow::Emulators
            | OptionRow::OnlinePlay
            | OptionRow::NintendoDs
            | OptionRow::GameHints
            | OptionRow::OnlineName => return,
            OptionRow::DsLayout => {
                self.state.ds_layout = self.ds_layout_default().step(right).as_str().to_string();
            }
            OptionRow::DsCursor => {
                let to = match self.ds_cursor_default() {
                    crate::input::Stick::ToggleL2 => crate::input::Stick::HoldL2,
                    _ => crate::input::Stick::ToggleL2,
                };
                self.state.ds_cursor = to.as_str().to_string();
            }
            OptionRow::BackupOn => return self.change_backup(row),
            OptionRow::DsScreen => {
                let to = self
                    .ds_screen()
                    .step_in(&crate::video_mode::VideoMode::DS, right);
                self.state.ds_screen = to.as_str().to_string();
            }
            OptionRow::PspScreen => {
                let to = self
                    .psp_screen()
                    .step_in(&crate::video_mode::VideoMode::PSP, right);
                self.state.psp_screen = to.as_str().to_string();
            }
            OptionRow::BackupNas
            | OptionRow::BackupUser
            | OptionRow::BackupPassword
            | OptionRow::BackupFolder
            | OptionRow::BackupNow
            | OptionRow::BackupRestore
            | OptionRow::RestoreItem(_)
            | OptionRow::NasFound(_)
            | OptionRow::NasAddress
            | OptionRow::FolderUse
            | OptionRow::FolderNew
            | OptionRow::FolderItem(_)
            | OptionRow::SavesNas
            | OptionRow::SavesSearch
            | OptionRow::SavesBackUpAll
            | OptionRow::SavesCardSpace
            | OptionRow::CartEdit(_)
            | OptionRow::SavesSystem(_)
            | OptionRow::SavesGame(_)
            | OptionRow::SavesNoMatch
            | OptionRow::GameSaveMenu
            | OptionRow::GameStatesMenu
            | OptionRow::GameSave
            | OptionRow::GameBackUp
            | OptionRow::GameBackup(_)
            | OptionRow::GameState(_)
            | OptionRow::GameNoStates
            | OptionRow::GameBackupsHeading
            | OptionRow::Hp(_)
            | OptionRow::FriendCode
            | OptionRow::FriendAdd
            | OptionRow::FriendRequest(_)
            | OptionRow::Friend(_)
            | OptionRow::FriendAsked(_)
            | OptionRow::FriendJoin
            | OptionRow::FriendInvite
            | OptionRow::FriendPlay
            | OptionRow::FriendRemove
            | OptionRow::SetupTime
            | OptionRow::SetupSignIn
            | OptionRow::SetupSkip
            | OptionRow::SetupDone
            | OptionRow::SetupPhone
            | OptionRow::SetupHandheld
            | OptionRow::SetupArrived
            | OptionRow::SetupSending
            | OptionRow::SetupWebDone
            | OptionRow::SetupScraperSignIn
            | OptionRow::FriendsOpen
            | OptionRow::HintKey
            | OptionRow::HintModel
            | OptionRow::HintFree => return,
            OptionRow::HintAi => return self.change_hint_option(row, right),
            OptionRow::FriendsOn => {
                s.friends = !s.friends;
                self.switch_friends();
            }
            OptionRow::FriendsOnline => s.friends_online = !s.friends_online,
            OptionRow::FriendsGame => s.friends_game = !s.friends_game,
            OptionRow::FriendToasts => s.friend_toasts = !s.friend_toasts,
            OptionRow::SavesAutoBackup => {
                s.auto_backups = step(&omega_store::AUTO_BACKUPS, s.auto_backups, right);
            }
            OptionRow::Relay => {
                let n = crate::netplay_lobby::RELAYS.len() as u8;
                s.relay = match right {
                    true => (s.relay + 1) % n,
                    false => (s.relay + n - 1) % n,
                };
            }
            // kept in default_core.ini, not the state
            OptionRow::DefaultCore(platform) => return self.step_default_core(platform, right),
            // A alone puts them back, not the arrows
            OptionRow::Switched(_) => return,
            OptionRow::Hardcore => {
                s.cheevos_hardcore = !s.cheevos_hardcore;
                self.switch_hardcore();
            }
            OptionRow::LidOff => {
                s.lid_off_min = step(&LID_OFF_MINUTES, s.lid_off_min, right);
                let timeout = self.lid_timeout();
                if let Some(power) = &mut self.power {
                    power.set_timeout(timeout);
                }
            }
        }
        self.persist();
    }
}
