//! The shelves: the one in view and the cart picked on it, the last pick remembered and gone
//! back to, a letter jumped to or a cart picked at random, and the shelf's pill.

use super::*;

impl App {
    /// The key a shelf is kept by: `recents`, `favorites`, or its system's.
    fn shelf_key(kind: ShelfKind) -> String {
        match kind {
            ShelfKind::Recents => "recents".to_string(),
            ShelfKind::Favorites => "favorites".to_string(),
            ShelfKind::System(p) => p.dir_name().to_ascii_lowercase(),
        }
    }

    /// Keeps the shelf and the cart picked, for the next boot to pick again.
    pub(crate) fn remember_pick(&mut self) {
        let kind = self.shelves[self.shelf_at].0;
        let cart = self.shelf().carts.get(self.shelf().index);
        let (stem, platform) = match cart {
            Some(c) => (c.stem.clone(), Some(c.platform)),
            None => (String::new(), None),
        };
        let shelf = Self::shelf_key(kind);
        let s = &mut self.state;
        if s.shelf == shelf && s.picked == stem && s.picked_platform == platform {
            return;
        }
        s.shelf = shelf;
        s.picked = stem;
        s.picked_platform = platform;
        self.persist();
    }

    /// The shelf and the cart picked when omega-zero last went off, picked again: on the shelf
    /// it was on, else on its system's, the shelf staying as it is when the cart is gone.
    pub(super) fn pick_last(&mut self) {
        let (key, stem, platform) = (
            self.state.shelf.clone(),
            self.state.picked.clone(),
            self.state.picked_platform,
        );
        if stem.is_empty() {
            return;
        }
        let holds = |shelf: &Shelf| {
            shelf
                .carts
                .iter()
                .position(|c| c.stem == stem && platform.is_none_or(|p| c.platform == p))
        };
        let on_kept = self
            .shelves
            .iter()
            .position(|(kind, _)| Self::shelf_key(*kind) == key)
            .and_then(|at| holds(&self.shelves[at].1).map(|i| (at, i)));
        let on_system = || {
            self.shelves
                .iter()
                .enumerate()
                .find_map(|(at, (kind, shelf))| {
                    matches!(kind, ShelfKind::System(_))
                        .then(|| holds(shelf))
                        .flatten()
                        .map(|i| (at, i))
                })
        };
        if let Some((at, i)) = on_kept.or_else(on_system) {
            self.shelf_at = at;
            self.shelf_mut().select(i);
        }
    }

    pub(crate) fn shelf(&self) -> &Shelf {
        &self.shelves[self.shelf_at].1
    }

    pub(crate) fn shelf_mut(&mut self) -> &mut Shelf {
        &mut self.shelves[self.shelf_at].1
    }

    pub(super) fn switch_shelf(&mut self, by: i32) {
        let Some(to) = self.next_shelf(by) else {
            return;
        };
        self.shelf_mut().release_hold();
        self.play_held = None;
        self.shelf_at = to;
        self.shelf_platform = omega_ui::Printed::default();
        self.pill_letter = None;
        self.shelf_named = None;
        self.name_pending = true;
    }

    /// Moves off a shelf left with nothing on it, as FAVORITES is once its last star is taken
    /// off, to the next shelf that has carts.
    pub(crate) fn leave_empty_shelf(&mut self) {
        self.switch_shelf(1);
    }

    /// R2 on the shelf: a cart other than the one picked, at random, for when nothing comes
    /// to mind.
    pub(super) fn pick_at_random(&mut self) {
        let n = self.shelf().carts.len();
        if n < 2 {
            return;
        }
        // the clock's milliseconds through a step of xorshift: random enough to pick a game
        let mut x = self.now().wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
        x ^= x >> 33;
        x ^= x << 21;
        let here = self.shelf().index;
        let other = (here + 1 + (x % (n as u64 - 1)) as usize) % n;
        self.shelf_mut().glide_to(other);
    }

    pub(super) fn jump_letter(&mut self, dir: i32) {
        let before = self.shelf().index;
        match dir > 0 {
            true => self.shelf_mut().jump_next_letter(),
            false => self.shelf_mut().jump_prev_letter(),
        }
        if self.shelf().index == before {
            return;
        }
        let Some(letter) = self.selected_stem().map(omega_store::initial) else {
            return;
        };
        if self.pill_letter != Some(letter) {
            self.shelf_platform = omega_ui::Printed::default();
        }
        self.pill_letter = Some(letter);
        self.shelf_named = None;
        self.name_pending = true;
    }

    fn next_shelf(&self, by: i32) -> Option<usize> {
        let n = self.shelves.len() as i32;
        (1..n)
            .map(|step| (self.shelf_at as i32 + by * step).rem_euclid(n) as usize)
            .find(|at| !self.shelves[*at].1.carts.is_empty())
    }

    pub(crate) fn seat_of(&self, stem: &str, platform: Option<Platform>) -> Option<(usize, usize)> {
        self.shelves
            .iter()
            .enumerate()
            .filter(|(_, (kind, _))| match kind.platform() {
                // a cart is seated from its own system's shelf, never from FAVORITES
                None => false,
                Some(p) => platform.is_none_or(|want| p == want),
            })
            .find_map(|(at, (_, shelf))| {
                shelf
                    .carts
                    .iter()
                    .position(|c| c.stem == stem)
                    .map(|i| (at, i))
            })
    }

    /// Each system's shelf, with its system.
    pub(super) fn system_shelves(&self) -> impl Iterator<Item = (Platform, &Shelf)> {
        self.shelves
            .iter()
            .filter_map(|(kind, shelf)| Some((kind.platform()?, shelf)))
    }

    /// The games on the shelf in view, in the order it stands them.
    pub fn shelf_stems(&self) -> Vec<String> {
        self.shelf().carts.iter().map(|c| c.stem.clone()).collect()
    }

    pub fn selected_stem(&self) -> Option<&str> {
        self.shelf()
            .carts
            .get(self.shelf().index)
            .map(|c| c.stem.as_str())
    }

    pub fn shelf_platform_name(&self) -> Option<&'static str> {
        self.next_shelf(1)?;
        Some(self.shelves[self.shelf_at].0.name())
    }

    pub fn set_shelf_platform_face(&mut self, face: TexId, w: u32) {
        self.shelf_platform = omega_ui::Printed::new(face, w);
    }

    pub fn clear_shelf_platform(&mut self) {
        self.shelf_platform = omega_ui::Printed::default();
    }

    /// What the shelf's pill shows: the letter jumped to, or the shelf's system.
    pub fn pill_text(&self) -> Option<String> {
        match self.pill_letter {
            Some(letter) => Some(letter.to_string()),
            None => self
                .shelves
                .get(self.shelf_at)
                .map(|(kind, _)| kind.pill().to_string()),
        }
    }

    /// How far below its place the shelf's pill is, in art pixels: it rises into place as a
    /// new system or letter is shown, and is out of sight while its face is still to come.
    pub(crate) fn pill_sink(&self) -> u32 {
        let Some(at) = self.shelf_named else {
            return omega_ui::kit::bar::SINK;
        };
        let t = self.now().saturating_sub(at) as f32 / PILL_IN_MS as f32;
        ((1.0 - ease(t.min(1.0))) * omega_ui::kit::bar::SINK as f32).round() as u32
    }
}
