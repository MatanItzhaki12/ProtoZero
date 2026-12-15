//! The game's picture and its controls: the video mode and screen filter, a PSP's screen and
//! stick, and which buttons the frontend keeps from the game.

use super::*;

impl App {
    pub fn set_video_mode(&mut self, mode: VideoMode) {
        self.video_mode = mode;
    }

    /// How a PSP game is shown when it was not set for itself: Settings > Gameplay's.
    pub fn psp_screen(&self) -> VideoMode {
        VideoMode::parse(&self.state.psp_screen).unwrap_or(VideoMode::Fit)
    }

    /// The game's menu: the game's picture stepped on among its system's modes, kept for the
    /// game.
    pub(crate) fn step_picture(&mut self, right: bool) {
        let Some(modes) = VideoMode::modes(self.platform) else {
            return;
        };
        let to = self.video_mode.step_in(modes, right);
        self.set_picture(to);
    }

    /// How the D-pad stands in for the stick in the game in play.
    pub(crate) fn stick_now(&self) -> crate::input::Stick {
        match (&self.root, &self.phase) {
            (Some(root), Phase::Playing { cart }) => {
                crate::input::stick_for(root, cart, self.platform)
            }
            _ => crate::input::Stick::Off,
        }
    }

    /// The game's menu: the PSP game's stick stepped on, kept for the game and handed to the pad.
    pub(crate) fn step_stick(&mut self, right: bool) {
        use crate::input::Stick;
        const ORDER: [Stick; 3] = [Stick::HoldL2, Stick::ToggleL2, Stick::Off];
        let at = ORDER
            .iter()
            .position(|s| *s == self.stick_now())
            .unwrap_or(0);
        let to = ORDER[if right { (at + 1) % 3 } else { (at + 2) % 3 }];
        if let (Some(root), Phase::Playing { cart }) = (&self.root, &self.phase) {
            if let Err(e) = crate::input::write_stick(root, cart, to) {
                crate::log!("psp_stick.ini: {e}");
            }
        }
        self.stick_pending = Some(to);
    }

    /// The stick a game's menu set since the last call, for the session's pad.
    pub fn take_stick(&mut self) -> Option<crate::input::Stick> {
        self.stick_pending.take()
    }

    pub fn source_rect(&self) -> [f32; 4] {
        video_mode::source_rect(self.platform, self.video_mode)
    }

    pub fn screen(&self) -> video_mode::Screen {
        video_mode::screen(self.platform, self.video_mode)
    }

    pub(super) fn frontend_owns_the_shoulders(&self) -> bool {
        matches!(self.phase, Phase::Playing { .. }) && self.platform.owns_shoulders()
    }

    /// What the buttons the systems disagree about do, for the game in the handheld or the last
    /// one there: a PlayStation game has L2 and R2 and nothing rewinds it, and only a handheld's
    /// screen has a colour correction for SELECT+Y to toggle.
    pub fn keys(&self) -> Keys {
        Keys {
            game_l2_r2: self.platform.game_owns_l2_r2(),
            rewind: self.platform.rewinds() && self.state.rewind && !self.hardcore(),
            colour: self.platform.colour_correction(),
            // SELECT+START opens the cart editor on the shelf alone, with nothing over it
            shelf: matches!(self.phase, Phase::Shelf)
                && self.core_picker.is_none()
                && self.cart_editor.is_none()
                && !self.unfavorite_asked,
        }
    }

    pub fn taken_buttons(&self) -> &'static [Btn] {
        if self.frontend_owns_the_shoulders() {
            &[Btn::L1, Btn::R1]
        } else {
            &[]
        }
    }

    pub fn takes_from_the_game(&self, action: Action) -> bool {
        match action {
            Action::GbaDown(btn) | Action::GbaUp(btn) => self.taken_buttons().contains(&btn),
            _ => false,
        }
    }

    pub(crate) fn set_picture(&mut self, mode: VideoMode) {
        if self.video_mode == mode {
            return;
        }
        self.video_mode = mode;
        let (Some(root), Phase::Playing { cart }) = (self.root.clone(), &self.phase) else {
            return;
        };
        if let Err(e) = video_mode::write_video_mode(&root, cart, mode) {
            crate::log!("video: could not write video_mode.ini: {e}");
        }
    }

    /// What a Game Boy or GBA game at 3x is drawn through.
    pub fn screen_filter(&self) -> omega_store::ScreenFilter {
        self.state.screen_filter
    }

    /// SELECT+A and SELECT+B in a game, as on Slot: the next screen filter, or the one before,
    /// named in a toast.
    pub(crate) fn step_screen_filter(&mut self, forward: bool) {
        self.state.screen_filter = self.state.screen_filter.step(forward);
        let now = self.now();
        self.hud.toast(Toast::Filter(self.state.screen_filter), now);
        self.persist();
    }

    pub fn colour_correction(&self) -> bool {
        self.state.colour_correction
    }

    pub fn take_colour_correction(&mut self) -> Option<bool> {
        self.colour_pending.take()
    }
}
