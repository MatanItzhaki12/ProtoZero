//! Drawing: the theme's backdrop, palette and font, the shelf, the cart seated and the game's
//! screen, and the shakes a refusal or a bump gives them.

use super::*;

impl App {
    /// What the shelf is drawn over now.
    pub fn backdrop(&self) -> Backdrop {
        Backdrop::resolve(
            self.state.backdrop,
            self.state.backdrop_moving,
            self.state.backdrop_colour,
            self.wallpaper.is_some(),
        )
    }

    /// The backdrop colour the kit's faces are drawn in, as an index in BACKDROP_COLOURS: a sync
    /// keys its faces on it, so a new colour in Settings > Theme re-tints every screen.
    pub fn palette_colour(&self) -> u8 {
        self.state.backdrop_colour
    }

    /// The kit's colours for the backdrop colour the player picked, wallpaper or not.
    pub fn palette(&self) -> &'static omega_ui::kit::palette::Palette {
        omega_ui::kit::palette::palette(self.palette_colour())
    }

    /// The font the bar's actions write their big words in: the bar's sync keys their faces on
    /// it, so a new font in Settings > Theme redraws the bar at once.
    pub fn font(&self) -> Font {
        match self.state.font {
            omega_store::Font::Bold => Font::Bold,
            omega_store::Font::Thin => Font::Thin,
        }
    }

    /// What the shelf's top bar is drawn in: the card's theme.txt when it has one,
    /// or else the kit's palette, so a new colour in Settings > Theme re-tints them too.
    pub fn chrome_colours(&self) -> ChromeColours {
        match &self.theme {
            Some(theme) => ChromeColours::themed(theme),
            None => ChromeColours::of(self.palette()),
        }
    }

    /// Draws the shelf's chrome in the card's own colours, as a Config/theme.txt does.
    pub fn set_theme(&mut self, theme: Option<Theme>) {
        self.theme = theme;
    }

    /// The pattern the frontend should make a picture of, when the background is one.
    pub fn backdrop_pattern(&self) -> Option<(BackdropStyle, u8)> {
        let b = self.backdrop();
        b.style.moves().then_some((b.style, b.colour))
    }

    pub fn set_backdrop_face(&mut self, tex: TexId, w: u32, style: BackdropStyle, colour: u8) {
        self.backdrop_face = Some((tex, w, style, colour));
    }

    pub(crate) fn draw_background(&self, out: &mut Vec<Draw>) {
        let b = self.backdrop();
        match (b.style, self.backdrop_face) {
            (BackdropStyle::Wallpaper, _) => draw_backdrop(self.wallpaper, out),
            (style, Some((tex, w, built, colour)))
                if style.moves() && built == style && colour == b.colour =>
            {
                draw_pattern((tex, w), backdrop_shift(style, b.moving, self.now()), out);
            }
            _ => draw_solid(b.colour, out),
        }
    }

    pub fn draw(&self, out: &mut Vec<Draw>) {
        // nothing under the opening's black, or the start notice's, need be drawn
        if self.opening_covers() || self.start_notice_covers() {
            self.draw_opening(out);
            self.draw_start_notice(out);
            return self.draw_boot_logo(out);
        }
        // the power screens stand over whatever POWER was held on
        if self.power_shown() {
            return self.draw_power(out);
        }
        // the backdrop never moves: the screens slide over it
        if backdrop_under(&self.phase) {
            self.draw_background(out);
        }
        match &self.slide {
            Some(slide) => {
                let (p, w) = (slide.progress(self.now()), out_w() as f32);
                self.draw_screen(&slide.from, offsets(slide.dir, End::Leaving, p, w), out);
                self.draw_screen(&self.phase, offsets(slide.dir, End::Arriving, p, w), out);
            }
            None => self.draw_screen(&self.phase, Offsets::NONE, out),
        }
        if self.pause_menu.is_some() && matches!(self.phase, Phase::Playing { .. }) {
            self.draw_pause_menu(out);
        }
        self.draw_friends(out);
        self.draw_bar(out);
        if matches!(
            self.phase,
            Phase::SetClock { .. } | Phase::About | Phase::Doze { .. }
        ) {
            return;
        }
        if let Some(picker) = self.core_picker_shown() {
            self.draw_core_picker(&picker, out);
        }
        if matches!(self.phase, Phase::Shelf) {
            self.draw_cart_editor(out);
        }
        if let Some(menu) = self.game_menu {
            self.draw_game_menu(menu, out);
        }
        if let Some(screen) = &self.disc_screen {
            self.draw_disc_screen(screen, out);
        }
        match self.phase {
            // the save states' panel holds the top: a toast stands over the bar instead
            Phase::Polaroids { .. } => {
                let bar = omega_ui::kit::action::TALL * omega_ui::SPRITE_PX;
                self.hud
                    .draw_above(self.now(), out_h().saturating_sub(bar) as f32, out);
            }
            _ => self.hud.draw_at(self.now(), self.top_bar_reach(), out),
        }
        self.draw_friend_note(out);
        self.draw_opening(out);
        self.draw_start_notice(out);
        self.draw_boot_logo(out);
    }

    /// How far down the screen the bar across the top reaches right now: all of it on the
    /// screens that show it, none on the rest, and what is left of it while it slides away or
    /// back with the shelf.
    fn top_bar_reach(&self) -> f32 {
        let shows = |phase: &Phase| match phase {
            Phase::Shelf | Phase::Ejecting { .. } | Phase::Polaroids { .. } => true,
            Phase::Inserting { resumed, .. } => !resumed,
            _ => false,
        };
        let reach = |phase: &Phase, off: Offsets| match shows(phase) {
            true => (TOP_BAR_H + off.bar_dy).max(0.0),
            false => 0.0,
        };
        match &self.slide {
            Some(slide) => {
                let (p, w) = (slide.progress(self.now()), out_w() as f32);
                let from = reach(&slide.from, offsets(slide.dir, End::Leaving, p, w));
                let to = reach(&self.phase, offsets(slide.dir, End::Arriving, p, w));
                from.max(to)
            }
            None => reach(&self.phase, Offsets::NONE),
        }
    }

    /// Draws `phase`, a screen of a slide or the one shown, moved by `off`. A menu screen
    /// moves as one; the shelf moves its carts and its top bar each their own way.
    pub(crate) fn draw_screen(&self, phase: &Phase, off: Offsets, out: &mut Vec<Draw>) {
        let start = out.len();
        match phase {
            Phase::Shelf => return self.draw_shelf(off, out),
            // the lone panels stand over the backdrop, with nothing between
            Phase::SetClock { .. } => self.draw_clock(out),
            // the modal stands over the backdrop, which shows round it
            Phase::Settings { row } => self.draw_settings(*row, out),
            Phase::Controls => self.draw_controls(out),
            Phase::Background(_) => self.draw_background_screen(out),
            Phase::Options(screen) if screen.typing.is_none() => {
                self.draw_options(screen.page, out);
                self.draw_saves_question(out);
            }
            Phase::Labels(_) if typing_of(phase).is_none() => self.draw_labels(out),
            // the modal and its panels stand over the backdrop, with nothing between
            Phase::Network(screen) if screen.typing.is_none() => self.draw_network(out),
            // the keyboard's modal stands on the backdrop itself
            Phase::Network(_) | Phase::Labels(_) | Phase::Options(_) => {
                if let Some(t) = typing_of(phase) {
                    self.draw_keyboard(&t, out);
                }
            }
            Phase::Bluetooth(_) => self.draw_bluetooth(out),
            Phase::Info(_) => self.draw_info(out),
            Phase::About => self.draw_about(out),
            Phase::Inserting { cart, resumed, .. } => {
                if !resumed {
                    self.shelf()
                        .draw_row(Some(cart), 0.0, self.seat(), 1.0, out);
                    self.draw_top_bar(out);
                }
                self.dive(cart, self.seat(), out);
            }
            Phase::Ejecting { cart, .. } => {
                self.shelf()
                    .draw_row(Some(cart), 0.0, self.seat(), 1.0, out);
                self.draw_top_bar(out);
                self.dive(cart, self.seat(), out);
            }
            Phase::Playing { cart } if self.screen < 1.0 => self.dive(cart, 0.0, out),
            Phase::Playing { .. } => self.push_game(out),
            // the save states over the game, under the shelf's top bar; the bar along the bottom
            // is drawn after every screen
            Phase::Polaroids { .. } => {
                self.push_game(out);
                if let Some(p) = &self.polaroids {
                    p.draw(out);
                }
                self.draw_top_bar(out);
                self.draw_delete(out);
            }
            Phase::Doze { .. } => out.push(Draw::Rect {
                x: 0.0,
                y: 0.0,
                w: out_w() as f32,
                h: out_h() as f32,
                colour: [0.0, 0.0, 0.0, 1.0],
            }),
        }
        for d in &mut out[start..] {
            *d = d.shifted(off.dx, off.dy);
        }
    }

    pub fn screen_shake(&self) -> f32 {
        self.shake_at(self.now())
    }

    pub fn shake_at(&self, now: Millis) -> f32 {
        self.shake_when(matches!(self.phase, Phase::Playing { .. }), now)
    }

    pub fn shelf_shake(&self) -> f32 {
        self.shake_when(self.on_shelf() && self.core_picker.is_none(), self.now())
    }

    fn shake_when(&self, mine: bool, now: Millis) -> f32 {
        if !mine {
            return 0.0;
        }
        self.refusal.map_or(0.0, |r| r.offset(now))
    }

    fn push_game(&self, out: &mut Vec<Draw>) {
        if self.game_visible() {
            out.push(Draw::Game);
        }
    }
}
