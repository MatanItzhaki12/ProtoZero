//! The game's picture and its controls: the video mode and screen filter, a PSP's screen and a
//! DS's layout, screens and stylus stick, and which buttons the frontend keeps from the game.

use super::*;

impl App {
    pub fn set_video_mode(&mut self, mode: VideoMode) {
        self.video_mode = mode;
    }

    /// How a PSP game is shown when it was not set for itself: Settings > Gameplay's.
    pub fn psp_screen(&self) -> VideoMode {
        VideoMode::parse(&self.state.psp_screen).unwrap_or(VideoMode::Fit)
    }

    /// How a DS game is shown when it was not set for itself: Settings' NINTENDO DS panel's.
    pub fn ds_screen(&self) -> VideoMode {
        VideoMode::parse(&self.state.ds_screen).unwrap_or(VideoMode::Actual)
    }

    /// The game's menu, or R2 in a DS game: the game's picture stepped on among its system's
    /// modes, kept for the game.
    pub(crate) fn step_picture(&mut self, right: bool) {
        let Some(modes) = VideoMode::modes(self.platform) else {
            return;
        };
        let to = self.video_mode.step_in(modes, right);
        self.set_picture(to);
    }

    /// R2 in a DS game: the next picture mode, said in a toast.
    pub(super) fn next_ds_picture(&mut self) {
        self.step_picture(true);
        let name = self.video_mode.name_for(self.platform);
        self.hud.toast(Toast::Picture(name), self.now());
    }

    /// How a DS game's screens are laid out when it was not set for itself: Settings' NINTENDO
    /// DS panel's.
    pub fn ds_layout_default(&self) -> omega_ds::Layout {
        omega_ds::Layout::parse(&self.state.ds_layout).unwrap_or_default()
    }

    /// Whether Fulldex lays out a DS game's screens when it was not set for itself: Settings'
    /// NINTENDO DS panel's.
    pub fn ds_fulldex_default(&self) -> bool {
        self.state.ds_fulldex
    }

    /// How L2 brings up a DS game's touch cursor when it was not set for itself.
    pub fn ds_cursor_default(&self) -> crate::input::Stick {
        crate::input::Stick::parse(&self.state.ds_cursor)
            .filter(|s| *s != crate::input::Stick::Off)
            .unwrap_or(crate::input::Stick::HoldL2)
    }

    /// How L2 works in the game in play by default: a DS game's cursor as Settings has it, a
    /// PSP game's stick held.
    pub fn stick_default(&self) -> crate::input::Stick {
        match self.platform.touch_on_l2() {
            true => self.ds_cursor_default(),
            false => crate::input::Stick::HoldL2,
        }
    }

    /// How the DS game in play's screens show, as the session started it, and whether the game
    /// has layouts of its own for Fulldex.
    pub fn set_ds_arrangement(&mut self, arrangement: omega_ds::Arrangement, has_fulldex: bool) {
        self.ds_arrangement = arrangement;
        self.ds_has_fulldex = has_fulldex;
    }

    pub fn ds_arrangement(&self) -> omega_ds::Arrangement {
        self.ds_arrangement
    }

    /// Whether the DS game in play has layouts of its own for Fulldex.
    pub fn ds_has_fulldex(&self) -> bool {
        self.ds_has_fulldex
    }

    /// The game's menu: the DS game's layout stepped on, kept for the game.
    pub(crate) fn step_ds_layout(&mut self, right: bool) {
        let layout = self.ds_arrangement.layout.step(right);
        if let (Some(root), Phase::Playing { cart }) = (&self.root, &self.phase) {
            if let Err(e) = crate::ds_screen::write_layout(root, cart, layout) {
                crate::log!("ds_layout.ini: {e}");
            }
        }
        self.ds_arrangement.layout = layout;
        self.ds_arrangement_pending = Some(self.ds_arrangement);
    }

    /// The game's menu: the DS game's Fulldex switched, kept for the game.
    pub(crate) fn toggle_ds_fulldex(&mut self) {
        let on = !self.ds_arrangement.fulldex;
        if let (Some(root), Phase::Playing { cart }) = (&self.root, &self.phase) {
            if let Err(e) = crate::ds_screen::write_fulldex(root, cart, on) {
                crate::log!("ds_fulldex.ini: {e}");
            }
        }
        self.ds_arrangement.fulldex = on;
        self.ds_arrangement_pending = Some(self.ds_arrangement);
    }

    /// SELECT+Y or the game's menu: the DS game's other screen made the large one.
    pub(crate) fn swap_ds_screens(&mut self) {
        if self.platform.two_screens() {
            self.ds_swap_pending = true;
        }
    }

    /// How the game's menu set the screens to show since the last call, for the session's
    /// emulator.
    pub fn take_ds_arrangement(&mut self) -> Option<omega_ds::Arrangement> {
        self.ds_arrangement_pending.take()
    }

    /// Whether the screens were swapped since the last call.
    pub fn take_ds_swap(&mut self) -> bool {
        std::mem::take(&mut self.ds_swap_pending)
    }

    /// How L2 works in the game in play: the D-pad as a PSP game's stick, or a DS game's cursor.
    pub(crate) fn stick_now(&self) -> crate::input::Stick {
        match (&self.root, &self.phase) {
            (Some(root), Phase::Playing { cart }) => {
                crate::input::stick_for(root, cart, self.platform, self.stick_default())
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
            touch_l2: self.platform.touch_on_l2(),
            swap: self.platform.two_screens(),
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
