//! Favorites, as Slot keeps them: Y on the shelf stars the cart picked, or takes its star off,
//! and every starred cart stands on a FAVORITES shelf of its own, the first of the shelves, once
//! there is one. A cart is starred by its system and its name, one to a line of
//! Config/favorites.txt as `gba/Pokemon - Emerald Version (USA, Europe)`, the file Slot writes,
//! so a card moved over from Slot keeps its favorites.
//!
//! FAVORITES stands its carts by system, in the shelves' order, and by name within each. Every
//! starred cart wears a gold star at its corner, on every shelf it stands on.
//!
//! RECENTS, once Settings > Shelf shows it, stands before FAVORITES: the last ten games put in,
//! the latest first, kept in Config/recents.txt in the same lines, as Slot keeps them.
//!
//! Both shelves draw each cart on the face its own system's shelf has for it, so a label that
//! arrives redraws them all, and a boot draws no face twice.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use omega_input::Millis;
use omega_store::{sort_key, Cart, Platform, CONFIG_DIR};
use omega_ui::{TexId, Toast};

use crate::app::App;

pub const FAVORITES_FILE: &str = "favorites.txt";
pub const RECENTS_FILE: &str = "recents.txt";

/// How many games RECENTS holds.
pub const RECENTS_MAX: usize = 10;

/// What a shelf holds: the carts of one system, the last games played, or the starred carts of
/// every system.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ShelfKind {
    Recents,
    Favorites,
    System(Platform),
}

impl ShelfKind {
    /// The system whose carts the shelf holds; none for FAVORITES, which holds any.
    pub fn platform(self) -> Option<Platform> {
        match self {
            ShelfKind::System(p) => Some(p),
            ShelfKind::Recents | ShelfKind::Favorites => None,
        }
    }

    /// What the shelf's pill says.
    pub fn pill(self) -> &'static str {
        match self {
            ShelfKind::System(p) => p.dir_name(),
            ShelfKind::Favorites => "FAVORITES",
            ShelfKind::Recents => "RECENTS",
        }
    }

    /// The shelf's name in full.
    pub fn name(self) -> &'static str {
        match self {
            ShelfKind::System(p) => p.name(),
            ShelfKind::Favorites => "Favorites",
            ShelfKind::Recents => "Recents",
        }
    }
}

fn favorites_path(root: &Path) -> PathBuf {
    root.join(CONFIG_DIR).join(FAVORITES_FILE)
}

fn recents_path(root: &Path) -> PathBuf {
    root.join(CONFIG_DIR).join(RECENTS_FILE)
}

/// The games put in last, the latest first.
pub fn read_recents(root: &Path) -> Vec<(Platform, String)> {
    std::fs::read_to_string(recents_path(root))
        .map(|text| {
            text.lines()
                .filter_map(parse_line)
                .take(RECENTS_MAX)
                .collect()
        })
        .unwrap_or_default()
}

pub fn write_recents(root: &Path, recents: &[(Platform, String)]) -> std::io::Result<()> {
    let text: String = recents
        .iter()
        .map(|(p, stem)| line_of(*p, stem) + "\n")
        .collect();
    crate::card_writer::write(&recents_path(root), text.into_bytes())
}

/// `cart` as the latest game put in, ahead of `recents`, which keep it once and ten at most.
pub fn with_recent(recents: &[(Platform, String)], cart: &Cart) -> Vec<(Platform, String)> {
    std::iter::once((cart.platform, cart.stem.clone()))
        .chain(
            recents
                .iter()
                .filter(|(p, s)| !(*p == cart.platform && *s == cart.stem))
                .cloned(),
        )
        .take(RECENTS_MAX)
        .collect()
}

/// Where a cart stands on FAVORITES: its system's place among the shelves, then its name.
fn favorite_key(cart: &Cart) -> (usize, (u8, String)) {
    let system = Platform::ALL
        .iter()
        .position(|p| *p == cart.platform)
        .unwrap_or(usize::MAX);
    (system, sort_key(&cart.stem))
}

/// A favorite's line: its system's folder in small letters, a slash, then its name.
fn line_of(platform: Platform, stem: &str) -> String {
    format!("{}/{stem}", platform.dir_name().to_ascii_lowercase())
}

fn parse_line(line: &str) -> Option<(Platform, String)> {
    let (dir, stem) = line.trim_end_matches('\r').split_once('/')?;
    let platform = Platform::ALL
        .into_iter()
        .find(|p| dir.eq_ignore_ascii_case(p.dir_name()))?;
    (!stem.is_empty()).then(|| (platform, stem.to_string()))
}

/// The carts starred on the card, in the order they were starred.
pub fn read_favorites(root: &Path) -> Vec<(Platform, String)> {
    std::fs::read_to_string(favorites_path(root))
        .map(|text| text.lines().filter_map(parse_line).collect())
        .unwrap_or_default()
}

pub fn write_favorites(root: &Path, favorites: &[(Platform, String)]) -> std::io::Result<()> {
    let text: String = favorites
        .iter()
        .map(|(p, stem)| line_of(*p, stem) + "\n")
        .collect();
    crate::card_writer::write(&favorites_path(root), text.into_bytes())
}

/// The starred carts among `carts`, in the order the shelf shows them: by name, as every shelf
/// is.
pub fn favorite_carts(carts: &[Cart], favorites: &[(Platform, String)]) -> Vec<Cart> {
    let mut found: Vec<Cart> = carts
        .iter()
        .filter(|c| {
            favorites
                .iter()
                .any(|(p, s)| *p == c.platform && *s == c.stem)
        })
        .cloned()
        .collect();
    found.sort_by_key(favorite_key);
    found
}

/// Where `cart` goes on a FAVORITES shelf of `carts`, kept by system, then by name.
fn place_in(carts: &[Cart], cart: &Cart) -> usize {
    let key = favorite_key(cart);
    carts
        .iter()
        .position(|c| favorite_key(c) > key)
        .unwrap_or(carts.len())
}

impl App {
    /// The FAVORITES shelf's place among the shelves.
    pub(crate) fn favorites_at(&self) -> Option<usize> {
        self.shelves
            .iter()
            .position(|(kind, _)| *kind == ShelfKind::Favorites)
    }

    /// The shelf in view is FAVORITES.
    pub fn on_favorites(&self) -> bool {
        self.shelves.get(self.shelf_at).map(|(k, _)| *k) == Some(ShelfKind::Favorites)
    }

    /// Whether `cart` is starred.
    pub fn is_favorite(&self, cart: &Cart) -> bool {
        self.favorites
            .iter()
            .any(|(p, s)| *p == cart.platform && *s == cart.stem)
    }

    /// Draws each cart on FAVORITES on its own system's face, once the faces are set.
    pub(crate) fn share_favorite_faces(&mut self) {
        for kind in [ShelfKind::Favorites, ShelfKind::Recents] {
            let Some(at) = self.shelves.iter().position(|(k, _)| *k == kind) else {
                continue;
            };
            let faces: Option<Vec<_>> = self.shelves[at]
                .1
                .carts
                .iter()
                .map(|c| self.face_of(c.platform, &c.stem))
                .collect();
            if let Some(faces) = faces {
                self.shelves[at].1.set_faces(faces);
            }
        }
        self.refresh_marks();
    }

    /// Whether the shelves may be stood again as the card changed: on the shelf or in a menu,
    /// never while a game is going in, playing, coming out or dozing in its slot, whose cart the
    /// shelf holds.
    pub fn may_restock(&self) -> bool {
        use crate::app::Phase;
        matches!(
            self.phase,
            Phase::Shelf
                | Phase::Settings { .. }
                | Phase::Controls
                | Phase::About
                | Phase::Network(_)
                | Phase::Bluetooth(_)
                | Phase::Info(_)
                | Phase::Labels(_)
                | Phase::Background(_)
                | Phase::Options(_)
                | Phase::SetClock { .. }
                | Phase::Doze { cart: None }
        )
    }

    /// Stands every shelf again on `carts`, the card's games as they are now: each system's
    /// shelf in place, its games' faces as they were, and a game added drawn on its face from
    /// `added`; then FAVORITES, RECENTS and the stars, in the order the shelves are sorted. The
    /// cart picked on each shelf stays picked, or the one at its place where it is gone. The faces
    /// of the games gone are handed back, for the games added later to be drawn on.
    pub fn restock(
        &mut self,
        carts: Vec<Cart>,
        added: &HashMap<(Platform, String), TexId>,
    ) -> Vec<TexId> {
        let mut freed = Vec::new();
        for (kind, shelf) in &mut self.shelves {
            let ShelfKind::System(platform) = *kind else {
                continue;
            };
            let picked = (
                shelf.index,
                shelf.carts.get(shelf.index).map(|c| c.stem.clone()),
            );
            let mine: Vec<(Cart, Option<TexId>)> = carts
                .iter()
                .filter(|c| c.platform == platform)
                .map(|c| {
                    let face = shelf
                        .find(&c.stem)
                        .and_then(|(_, face)| face)
                        .or_else(|| added.get(&(platform, c.stem.clone())).copied());
                    (c.clone(), face)
                })
                .collect();
            for old in &shelf.carts {
                if !mine.iter().any(|(c, _)| c.stem == old.stem) {
                    freed.extend(shelf.find(&old.stem).and_then(|(_, face)| face));
                }
            }
            shelf.replace(mine);
            let at = picked
                .1
                .and_then(|stem| shelf.carts.iter().position(|c| c.stem == stem))
                .unwrap_or_else(|| picked.0.min(shelf.carts.len().saturating_sub(1)));
            shelf.select(at);
        }
        if let Some(at) = self.favorites_at() {
            let picked = self.shelves[at]
                .1
                .carts
                .get(self.shelves[at].1.index)
                .map(|c| c.stem.clone());
            let starred = favorite_carts(&carts, &self.favorites);
            let faces: Vec<(Cart, Option<TexId>)> = starred
                .into_iter()
                .map(|c| {
                    let face = self.face_of(c.platform, &c.stem);
                    (c, face)
                })
                .collect();
            let shelf = &mut self.shelves[at].1;
            shelf.replace(faces);
            if let Some(i) = picked.and_then(|p| shelf.carts.iter().position(|c| c.stem == p)) {
                shelf.select(i);
            }
        }
        self.sort_shelves();
        self.refresh_recents();
        self.refresh_marks();
        if self.shelf().carts.is_empty() {
            self.leave_empty_shelf();
        }
        freed
    }

    /// The games named are to have their faces drawn again: their labels, as the card has
    /// them now, cut on the label workers.
    pub fn redraw_faces(&mut self, games: Vec<(Platform, String)>) {
        for game in games {
            if !self.stale_faces.contains(&game) {
                self.stale_faces.push(game);
            }
        }
    }

    /// Puts the star on every starred cart, on every shelf.
    pub(crate) fn refresh_marks(&mut self) {
        let favorites = std::mem::take(&mut self.favorites);
        for (_, shelf) in &mut self.shelves {
            let marks = shelf
                .carts
                .iter()
                .map(|c| {
                    favorites
                        .iter()
                        .any(|(p, s)| *p == c.platform && *s == c.stem)
                })
                .collect();
            shelf.set_marks(marks);
        }
        self.favorites = favorites;
    }

    /// Whether the shelf is drawn in the Trainer style: over one of its backgrounds, Capture or
    /// Tall Grass. Its favorites wear a capture ball rather than the star.
    pub fn trainer(&self) -> bool {
        matches!(
            self.backdrop().style,
            omega_store::BackdropStyle::Capture | omega_store::BackdropStyle::Grass
        )
    }

    /// The mark every favorite wears, uploaded: the star, or the Trainer style's capture ball.
    pub fn set_mark_face(&mut self, tex: omega_ui::TexId) {
        for (_, shelf) in &mut self.shelves {
            shelf.set_mark(tex);
        }
    }

    /// The carts RECENTS shows now: the last games put in that are still on the card, or none
    /// while Settings > Shelf hides it.
    fn recent_carts(&self) -> Vec<(Cart, Option<omega_ui::TexId>)> {
        if !self.state.show_recents {
            return Vec::new();
        }
        self.recents
            .iter()
            .filter_map(|(p, stem)| {
                let (_, shelf) = self
                    .shelves
                    .iter()
                    .find(|(k, _)| *k == ShelfKind::System(*p))?;
                let (cart, face) = shelf.find(stem)?;
                Some((cart.clone(), face))
            })
            .collect()
    }

    /// Stands RECENTS again as the list and the setting have it, moving off it once it is
    /// empty.
    pub(crate) fn refresh_recents(&mut self) {
        let Some(at) = self
            .shelves
            .iter()
            .position(|(k, _)| *k == ShelfKind::Recents)
        else {
            return;
        };
        let carts = self.recent_carts();
        self.shelves[at].1.replace(carts);
        self.refresh_marks();
        if self.shelf_at == at && self.shelf().carts.is_empty() {
            self.leave_empty_shelf();
        }
    }

    /// Stands each system's shelf, and FAVORITES, in the order Settings › Shelf › Sort Games
    /// asks: by name, or by how long each game has been played, the most first and the rest by
    /// name. The cart picked stays the one picked, and a shelf already in that order is left as
    /// it is, so nothing moves under the cursor for nothing.
    pub(crate) fn sort_shelves(&mut self) {
        let by_play = self.state.shelf_by_play;
        let log = &self.play_log;
        let key = |c: &Cart| {
            let secs = if by_play {
                log.of(c.platform, &c.stem).map_or(0, |p| p.secs)
            } else {
                0
            };
            (std::cmp::Reverse(secs), favorite_key(c))
        };
        for (kind, shelf) in &mut self.shelves {
            if !matches!(kind, ShelfKind::System(_) | ShelfKind::Favorites) {
                continue;
            }
            let mut order: Vec<usize> = (0..shelf.carts.len()).collect();
            order.sort_by_key(|&i| key(&shelf.carts[i]));
            if order.iter().enumerate().all(|(at, &i)| at == i) {
                continue;
            }
            let picked = shelf.carts.get(shelf.index).map(|c| c.stem.clone());
            let carts: Vec<(Cart, Option<omega_ui::TexId>)> = order
                .iter()
                .filter_map(|&i| {
                    let (cart, face) = shelf.find(&shelf.carts[i].stem)?;
                    Some((cart.clone(), face))
                })
                .collect();
            shelf.replace(carts);
            if let Some(at) = picked.and_then(|p| shelf.carts.iter().position(|c| c.stem == p)) {
                shelf.select(at);
            }
        }
        self.refresh_marks();
    }

    /// `cart` goes in: it is the latest game on RECENTS.
    pub(crate) fn note_recent(&mut self, cart: &Cart) {
        self.recents = with_recent(&self.recents, cart);
        if let Some(root) = &self.root {
            if let Err(e) = write_recents(root, &self.recents) {
                crate::log!("{RECENTS_FILE}: {e}");
            }
        }
        // on RECENTS, the cart going in is its first now, and stays the one picked
        if self.state.show_recents {
            self.refresh_recents();
        }
    }

    /// Y on the shelf: stars the cart picked, or takes its star off, and says which.
    pub(crate) fn toggle_favorite(&mut self, now: Millis) {
        let Some(cart) = self.shelf().carts.get(self.shelf().index).cloned() else {
            return;
        };
        let Some(at) = self.favorites_at() else {
            return;
        };
        let starred = self.is_favorite(&cart);
        if starred {
            self.favorites
                .retain(|(p, s)| !(*p == cart.platform && *s == cart.stem));
            let fav = &mut self.shelves[at].1;
            if let Some(i) = fav
                .carts
                .iter()
                .position(|c| c.platform == cart.platform && c.stem == cart.stem)
            {
                fav.remove(i);
            }
        } else {
            self.favorites.push((cart.platform, cart.stem.clone()));
            let face = self.face_of(cart.platform, &cart.stem);
            let fav = &mut self.shelves[at].1;
            let i = place_in(&fav.carts, &cart);
            fav.insert(i, cart, face);
        }
        self.refresh_marks();
        if let Some(root) = &self.root {
            if let Err(e) = write_favorites(root, &self.favorites) {
                crate::log!("{FAVORITES_FILE}: {e}");
            }
        }
        self.hud.toast(
            match starred {
                true => Toast::Unfavorited,
                false => Toast::Favorited,
            },
            now,
        );
        // the last star taken off FAVORITES leaves nothing there: on to the next shelf
        if self.on_favorites() && self.shelf().carts.is_empty() {
            self.leave_empty_shelf();
        }
    }

    /// Whether the shelf on screen is RECENTS.
    pub fn on_recents(&self) -> bool {
        self.shelves
            .get(self.shelf_at)
            .is_some_and(|(k, _)| *k == ShelfKind::Recents)
    }

    /// X on RECENTS, as on Slot: it asks whether to take the game picked off it.
    pub(crate) fn ask_remove_recent(&mut self) {
        if self.shelf().carts.get(self.shelf().index).is_some() {
            self.ask(crate::options::Ask::RemoveRecent);
        }
    }

    /// RECENTS' question answered yes: takes the game picked off it, and says so. The game
    /// stays on its own shelf; only its place in the list of the last ones played goes.
    pub(crate) fn remove_recent(&mut self, now: Millis) {
        let Some(cart) = self.shelf().carts.get(self.shelf().index).cloned() else {
            return;
        };
        self.recents
            .retain(|(p, s)| !(*p == cart.platform && *s == cart.stem));
        if let Some(root) = &self.root {
            if let Err(e) = write_recents(root, &self.recents) {
                crate::log!("{RECENTS_FILE}: {e}");
            }
        }
        let index = self.shelf().index;
        self.refresh_recents();
        // the pick stays where it was, on the game that moved up into the gap
        if self.on_recents() {
            let last = self.shelf().carts.len().saturating_sub(1);
            self.shelf_mut().select(index.min(last));
        }
        self.hud.toast(Toast::RecentRemoved, now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_lines_slot_writes() {
        assert_eq!(
            parse_line("gba/Pokemon - Emerald Version (USA, Europe)"),
            Some((
                Platform::Gba,
                "Pokemon - Emerald Version (USA, Europe)".into()
            ))
        );
        assert_eq!(
            parse_line("gbc/Pokemon - Crystal Version (USA, Europe) (Rev 1)\r"),
            Some((
                Platform::Gbc,
                "Pokemon - Crystal Version (USA, Europe) (Rev 1)".into()
            ))
        );
        assert_eq!(
            parse_line("gb/Tetris (World) (Rev 1)").unwrap().0,
            Platform::Gb
        );
        assert_eq!(parse_line("snes/a/b").unwrap().1, "a/b");
        assert_eq!(parse_line("nes/Zelda"), None);
        assert_eq!(parse_line("gba/"), None);
        assert_eq!(parse_line(""), None);
    }

    /// A card from 2.8 lists DS games among its favorites and recents: they are passed over,
    /// and the rest read as they were.
    #[test]
    fn a_ds_game_kept_from_before_the_ds_was_removed_is_passed_over() {
        let d = tempfile::tempdir().unwrap();
        let config = d.path().join(CONFIG_DIR);
        std::fs::create_dir_all(&config).unwrap();
        let text = "nds/Pokemon Platinum\ngba/Emerald\nNDS/Pokemon White 2\npsp/Daxter\n";
        std::fs::write(config.join(FAVORITES_FILE), text).unwrap();
        std::fs::write(config.join(RECENTS_FILE), text).unwrap();
        let want = vec![
            (Platform::Gba, "Emerald".to_string()),
            (Platform::Psp, "Daxter".to_string()),
        ];
        assert_eq!(read_favorites(d.path()), want);
        assert_eq!(read_recents(d.path()), want);
    }

    #[test]
    fn writes_them_back_the_same_way() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join(CONFIG_DIR)).unwrap();
        let favs = vec![
            (Platform::Gba, "Mega Man Zero (USA, Europe)".to_string()),
            (Platform::Gb, "Tetris (World) (Rev 1)".to_string()),
        ];
        write_favorites(dir.path(), &favs).unwrap();
        let text = std::fs::read_to_string(favorites_path(dir.path())).unwrap();
        assert_eq!(
            text,
            "gba/Mega Man Zero (USA, Europe)\ngb/Tetris (World) (Rev 1)\n"
        );
        assert_eq!(read_favorites(dir.path()), favs);
    }

    #[test]
    fn a_new_favorite_takes_its_place_by_name() {
        let cart = |stem: &str| Cart {
            platform: Platform::Gba,
            stem: stem.into(),
            rom: PathBuf::new(),
            label: None,
            title: String::new(),
            code: String::new(),
            shell: None,
        };
        let row = [cart("Advance Wars"), cart("Metroid Fusion"), cart("Zelda")];
        let gb = Cart {
            platform: Platform::Gb,
            ..cart("Alleyway")
        };
        assert_eq!(
            place_in(&row, &gb),
            3,
            "a Game Boy cart goes after the GBA's"
        );
        assert_eq!(place_in(&row, &cart("Golden Sun")), 1);
        assert_eq!(place_in(&row, &cart("4 Games")), 0);
        assert_eq!(place_in(&row, &cart("Zoo")), 3);
    }
}

#[cfg(test)]
mod recents_tests {
    use super::*;

    fn cart(platform: Platform, stem: &str) -> Cart {
        Cart {
            platform,
            stem: stem.into(),
            rom: PathBuf::new(),
            label: None,
            title: String::new(),
            code: String::new(),
            shell: None,
        }
    }

    #[test]
    fn the_latest_comes_first_once_and_ten_at_most() {
        let mut recents: Vec<(Platform, String)> = (0..RECENTS_MAX)
            .map(|i| (Platform::Gba, format!("Game {i}")))
            .collect();
        recents = with_recent(&recents, &cart(Platform::Gba, "Game 4"));
        assert_eq!(recents[0].1, "Game 4");
        assert_eq!(recents.len(), RECENTS_MAX);
        assert_eq!(recents.iter().filter(|(_, s)| s == "Game 4").count(), 1);
        recents = with_recent(&recents, &cart(Platform::Gb, "Tetris"));
        assert_eq!(recents[0], (Platform::Gb, "Tetris".into()));
        assert_eq!(recents.len(), RECENTS_MAX, "the oldest falls off");
    }

    #[test]
    fn favorites_stand_by_system_then_by_name() {
        let carts = [
            cart(Platform::Gbc, "Pokemon Crystal"),
            cart(Platform::Gb, "Tetris"),
            cart(Platform::Gba, "Zero"),
            cart(Platform::Gba, "Emerald"),
            cart(Platform::Gb, "Alleyway"),
        ];
        let all: Vec<_> = carts.iter().map(|c| (c.platform, c.stem.clone())).collect();
        let order: Vec<_> = favorite_carts(&carts, &all)
            .into_iter()
            .map(|c| c.stem)
            .collect();
        assert_eq!(
            order,
            ["Emerald", "Zero", "Alleyway", "Tetris", "Pokemon Crystal"]
        );
    }
}
