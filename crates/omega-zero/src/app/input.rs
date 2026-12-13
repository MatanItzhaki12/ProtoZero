//! Input: a button or a key's action taken where the screen in front of it wants it, and
//! the volume and brightness keys, which work over every screen.

use super::*;

impl App {
    /// Acts on a press, and makes the menus' sound for what it changed.
    pub fn apply(&mut self, action: Action) {
        let before = self.sound_mark();
        // the volume moved by itself, where it was heard to: what the buttons said, and when
        if matches!(
            action,
            Action::VolumeUp | Action::VolumeDown | Action::MuteToggle
        ) {
            crate::log!("sound: {action:?} on {:?}", self.output());
        }
        self.press(action);
        self.sound_for_press(&before, action);
    }

    pub(super) fn press(&mut self, action: Action) {
        // START on the shelf opens the core picker as it is let go, unless another button
        // came between, making START part of a chord
        if !matches!(action, Action::GbaUp(_) | Action::GbaDown(Btn::Start)) {
            self.shelf_start = false;
        }
        let taken = self.opening_takes(action) || self.start_notice_takes(action);
        self.press_ends_boot_fade(action);
        if taken {
            return;
        }
        match self.power_screen {
            Some(PowerScreen::Menu(_)) => match action {
                Action::LidClose => return self.doze(),
                Action::LidOpen => return self.wake(),
                _ => return self.power_input(action),
            },
            // nothing can be pressed while the handheld goes down
            Some(PowerScreen::Going(_)) => return,
            None => {}
        }
        match action {
            Action::LidClose => return self.doze(),
            Action::LidOpen => return self.wake(),
            Action::PowerPress => {
                if self.link_active() {
                    self.end_link();
                    return;
                }
                self.woke_on_press = matches!(self.phase, Phase::Doze { .. });
                if self.woke_on_press {
                    self.wake();
                }
                return self.flush_resume();
            }
            Action::PowerTap => return self.power_press(),
            // holding POWER powers off at once, with no menu between; START pressed while it
            // is held restarts instead
            Action::PowerHold => return self.power_off_now(),
            Action::PowerRestart => return self.restart_now(),
            Action::PowerOff => return,
            _ => {}
        }
        let clock = matches!(self.phase, Phase::SetClock { .. });
        if !clock && self.adjust(action) {
            return;
        }
        // A press during a slide ends it, then acts on the screen it arrived at. A release
        // does not: a tap's own release, or the one SELECT hands the game after its tap,
        // would end the slide its press began.
        if !matches!(action, Action::GbaUp(_)) {
            self.finish_slide();
        }
        if action == Action::Friends {
            return self.toggle_friends();
        }
        if self.friends_menu().is_some() {
            return self.friends_input(action);
        }
        if clock {
            return self.clock_input(action);
        }
        match action {
            Action::GbaUp(Btn::Left) => self.shelf_mut().release_left(),
            Action::GbaUp(Btn::Right) => self.shelf_mut().release_right(),
            _ => {}
        }
        if self.pause_menu.is_some() {
            return self.pause_input(action);
        }
        if self.game_menu.is_some() {
            return self.game_menu_input(action);
        }
        if self.disc_screen.is_some() {
            return self.disc_input(action);
        }
        let now = self.now();
        match self.phase {
            Phase::Shelf if self.unfavorite_asked => self.unfavorite_input(action),
            // the cart editor over the shelf has every press while it is up
            Phase::Shelf if self.cart_editor.is_some() => self.cart_editor_input(action),
            Phase::Shelf if action == Action::CartEditor && self.core_picker.is_none() => {
                self.open_cart_editor();
            }
            Phase::Shelf => match action {
                // the shelf's buttons are Slot's: START picks the core (X too, as it always
                // did, but on RECENTS, where X takes the game off it), MENU opens Settings and
                // Y stars the cart
                Action::GbaDown(Btn::X) if self.core_picker.is_none() && self.on_recents() => {
                    self.remove_recent(now);
                }
                Action::GbaDown(Btn::Start) if self.core_picker.is_none() => {
                    self.shelf_start = true;
                }
                Action::GbaUp(Btn::Start) if self.core_picker.is_none() => {
                    if std::mem::take(&mut self.shelf_start) {
                        self.open_core_picker();
                    }
                }
                Action::GbaDown(Btn::X) if self.core_picker.is_none() => self.open_core_picker(),
                _ if self.core_picker.is_some() => self.core_picker_input(action),
                Action::QuickMenu => self.open_settings(),
                Action::GbaDown(Btn::Y) => self.favorite_pressed(now),
                Action::SelectTap => self.go(Phase::Controls, Dir::Deeper),
                Action::GbaDown(Btn::Up) => self.jump_letter(-1),
                Action::GbaDown(Btn::Down) => self.jump_letter(1),
                Action::ShelfLeft | Action::GbaDown(Btn::Left) => self.shelf_mut().hold_left(now),
                Action::ShelfRight | Action::GbaDown(Btn::Right) => {
                    self.shelf_mut().hold_right(now);
                }
                Action::GbaDown(Btn::A) => self.play_held = Some(now),
                Action::GbaUp(Btn::A) => {
                    if self.play_held.take().is_some() {
                        self.insert(!self.state.auto_load);
                    }
                }
                Action::Insert => self.insert(!self.state.auto_load),
                Action::GbaDown(Btn::L1) => self.switch_shelf(-1),
                Action::GbaDown(Btn::R1) => self.switch_shelf(1),
                // L2 back to the shelf's first cart, R2 to one picked at random
                Action::RewindStart | Action::GbaDown(Btn::L2) => self.shelf_mut().glide_to(0),
                Action::FfStart | Action::GbaDown(Btn::R2) => self.pick_at_random(),
                _ => {}
            },
            Phase::Inserting { .. } if action == Action::Eject => self.eject(),
            Phase::Playing { .. } => match action {
                Action::GbaDown(Btn::L1) if self.frontend_owns_the_shoulders() => {
                    self.set_picture(VideoMode::Stretch);
                }
                Action::GbaDown(Btn::R1) if self.frontend_owns_the_shoulders() => {
                    self.set_picture(VideoMode::Actual);
                }
                Action::Eject => self.eject(),
                Action::QuickMenu => self.open_pause_menu(),
                Action::GameMenu => self.game_menu_shortcut(),
                Action::Polaroids => self.open_polaroids(),
                Action::FilterNext => self.step_screen_filter(true),
                Action::FilterPrev => self.step_screen_filter(false),
                Action::Screenshot => self.take_screenshot(),
                Action::SaveState => self.save_state(),
                Action::LoadState => self.load_newest(),
                Action::RewindStart if !self.may_rewind() => self.refuse(),
                // a DS game has no fast-forward: R2 steps its picture on (Integer, Fit, Stretch)
                Action::FfStart if self.platform == Platform::Nds => self.next_ds_picture(),
                // Fast Forward OFF: R2 does nothing, as on Slot
                Action::FfStart if self.state.ff_speed == 0 => {}
                Action::FfStart if !self.may_fast_forward() => self.refuse(),
                _ => {}
            },
            Phase::Polaroids { .. } if self.delete_asked => self.delete_input(action),
            Phase::Polaroids { .. } => match action {
                Action::GbaDown(Btn::X) => self.ask_delete(),
                Action::ShelfLeft | Action::GbaDown(Btn::Left) => self.flick(Polaroids::left),
                Action::ShelfRight | Action::GbaDown(Btn::Right) => self.flick(Polaroids::right),
                Action::GbaDown(Btn::A) => self.load_selected(),
                Action::GbaDown(Btn::B) | Action::Polaroids => self.close_polaroids(),
                _ => {}
            },
            Phase::About => self.about_input(action),
            Phase::Settings { row } => self.settings_input(row, action),
            Phase::Controls => self.controls_input(action),
            Phase::Network(_) => self.network_input(action),
            Phase::Bluetooth(_) => self.bluetooth_input(action),
            Phase::Info(_) => self.info_input(action),
            Phase::Labels(_) => self.labels_input(action),
            Phase::Background(_) => self.background_input(action),
            Phase::Options(_) => self.options_input(action),
            _ => {}
        }
    }

    pub fn apply_at(&mut self, action: Action, now: Millis) {
        self.clock = now as f64;
        self.apply(action);
    }

    fn adjust(&mut self, action: Action) -> bool {
        if action == Action::MuteToggle {
            self.mute_toggle();
            return true;
        }
        if action == Action::SwapScreens {
            self.swap_ds_screens();
            return true;
        }
        if action == Action::ColourCorrectionToggle {
            self.toggle_colour_correction();
            let said = match self.state.colour_correction {
                true => Toast::ColourOn,
                false => Toast::ColourOff,
            };
            self.hud.toast(said, self.now());
            return true;
        }
        let s = &self.state;
        let (kind, value) = match action {
            Action::BrightnessUp => (HudKind::Brightness, up(s.brightness, 1, BRIGHTNESS_MAX)),
            Action::BrightnessDown => (HudKind::Brightness, s.brightness.saturating_sub(1)),
            Action::BlueLightUp => (HudKind::BlueLight, up(s.blue_light, 1, BLUE_LIGHT_MAX)),
            Action::BlueLightDown => (HudKind::BlueLight, s.blue_light.saturating_sub(1)),
            Action::VolumeUp => (HudKind::Volume, up(self.level(), VOLUME_STEP, VOLUME_MAX)),
            Action::VolumeDown => (HudKind::Volume, self.level().saturating_sub(VOLUME_STEP)),
            _ => return false,
        };
        if kind == HudKind::Volume {
            self.remember_volume();
        }
        let level = match kind {
            HudKind::Brightness => &mut self.state.brightness,
            HudKind::BlueLight => &mut self.state.blue_light,
            HudKind::Volume if self.on_headphones() => &mut self.state.volume_hp,
            HudKind::Volume => &mut self.state.volume,
            HudKind::Rewind => return false,
        };
        let moved = *level != value;
        *level = value;
        let unmuted = kind == HudKind::Volume && std::mem::take(self.muted_mut());
        let (shown, now) = (self.hud_value(kind, value), self.now());
        self.hud.show(kind, shown, self.muted(), now);
        if let (HudKind::Brightness, Some(power)) = (kind, &mut self.power) {
            power.set_backlight(value);
        }
        if moved || unmuted {
            self.persist();
        }
        true
    }

    fn remember_volume(&mut self) {
        if self.vol_before.len() == 2 {
            self.vol_before.remove(0);
        }
        self.vol_before
            .push((self.level(), self.muted(), self.now()));
    }

    fn mute_toggle(&mut self) {
        let now = self.now();
        if let Some((volume, muted, _)) = self
            .vol_before
            .iter()
            .find(|(_, _, at)| now.saturating_sub(*at) <= MUTE_CHORD_MS)
            .copied()
        {
            *self.level_mut() = volume;
            *self.muted_mut() = muted;
        }
        self.vol_before.clear();
        let muted = !self.muted();
        *self.muted_mut() = muted;
        self.hud
            .show(HudKind::Volume, self.output_volume(), muted, now);
        self.persist();
    }

    fn hud_value(&self, kind: HudKind, value: u8) -> u8 {
        match kind {
            HudKind::Volume => self.output_volume(),
            _ => value,
        }
    }

    fn flick(&mut self, step: fn(&mut Polaroids)) {
        if let Some(p) = &mut self.polaroids {
            step(p);
        }
    }
}
