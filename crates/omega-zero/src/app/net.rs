//! The network's work as the app sees it: the Wi-Fi and Bluetooth switched and watched, the
//! cart labels fetched for the carts in view, and the check for an update.

use super::*;

impl App {
    /// How closely the radio is watched: the Network screen, and SSH opened from it, keep what
    /// X's scans found, Settings names the network joined, and the shelf's top bar and Labels
    /// only need to know whether there is one.
    pub fn wifi_watch(&self) -> Watch {
        if self.pause_page() == Some(crate::pause_menu::PausePage::Networks) {
            return Watch::Networks;
        }
        match self.phase {
            Phase::Network(_) | Phase::Info(_) => Watch::Networks,
            Phase::Settings { .. } => Watch::Status,
            Phase::Shelf | Phase::Inserting { .. } | Phase::Ejecting { .. } | Phase::Labels(_) => {
                Watch::Glance
            }
            // first boot's steps go by whether a network is joined
            _ if self.in_setup() => Watch::Status,
            _ => Watch::Idle,
        }
    }

    /// Wi-Fi has a network joined.
    pub(crate) fn online(&self) -> bool {
        self.wifi.status().joined()
    }

    /// The carts with no label, and the PlayStation discs with none, for a sync to look up.
    pub(crate) fn label_wants(&self) -> Vec<Want> {
        crate::label_sync::wants(self.root.as_deref(), self.carts())
    }

    /// Puts each label a sync saved on its cart, for the frontend to redraw the cart with.
    pub(super) fn take_labels(&mut self) {
        let Some(root) = self.root.clone() else {
            return;
        };
        for (platform, stem) in self.labels.take_fresh() {
            let path = crate::label_sync::label_path(&root, platform, &stem);
            let mut found = false;
            for (kind, shelf) in &mut self.shelves {
                if *kind != ShelfKind::Favorites && kind.platform() != Some(platform) {
                    continue;
                }
                let cart = shelf
                    .carts
                    .iter_mut()
                    .find(|c| c.platform == platform && c.stem == stem);
                let Some(cart) = cart else {
                    continue;
                };
                found = true;
                // a later disc's label, saved under the disc's own name, leaves the game's as
                // it was
                if path.is_file() {
                    cart.label = Some(path.clone());
                }
            }
            if !found {
                continue;
            }
            self.stale_faces.push((platform, stem));
        }
    }

    /// The carts whose faces must be drawn again, with the faces they are drawn on now.
    pub fn take_stale_faces(&mut self) -> Vec<(Cart, TexId)> {
        let stale = std::mem::take(&mut self.stale_faces);
        self.faces_of(stale)
    }

    /// The carts named, with the faces they are drawn on now.
    pub fn faces_of(&self, carts: Vec<(Platform, String)>) -> Vec<(Cart, TexId)> {
        carts
            .into_iter()
            .filter_map(|(platform, stem)| {
                let (_, shelf) = self.system_shelves().find(|(p, _)| *p == platform)?;
                let (cart, face) = shelf.find(&stem)?;
                Some((cart.clone(), face?))
            })
            .collect()
    }

    /// The face the cart `stem` of `platform` is drawn on now.
    pub fn face_of(&self, platform: Platform, stem: &str) -> Option<TexId> {
        let (_, shelf) = self.system_shelves().find(|(p, _)| *p == platform)?;
        shelf.find(stem)?.1
    }

    /// Every cart once, the shelf in view first and on each shelf the carts nearest its picked
    /// one first, either way round: the order a boot draws their labels in, so the ones on
    /// screen come first, on FAVORITES and RECENTS as on a system's shelf.
    pub fn carts_nearest_first(&self) -> Vec<&Cart> {
        let n = self.shelves.len();
        let mut carts = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for (_, shelf) in self.shelves.iter().cycle().skip(self.shelf_at).take(n) {
            let len = shelf.carts.len();
            let mut row: Vec<(usize, &Cart)> = shelf.carts.iter().enumerate().collect();
            row.sort_by_key(|(i, _)| {
                let d = i.abs_diff(shelf.index);
                d.min(len - d)
            });
            let fresh = row
                .into_iter()
                .map(|(_, c)| c)
                .filter(|c| seen.insert((c.platform as u8, c.stem.as_str())));
            carts.extend(fresh);
        }
        carts
    }

    /// Which shelf is in view and which cart on it is picked: a change brings the carts now on
    /// screen to the front of the label queue.
    pub fn view_key(&self) -> (usize, usize) {
        (self.shelf_at, self.shelf().index)
    }

    /// The carts on screen now, the picked one first and then out to either side.
    pub fn carts_in_view(&self) -> Vec<(Platform, String)> {
        let shelf = self.shelf();
        [0, -1, 1, -2, 2, -3, 3]
            .into_iter()
            .filter_map(|off| shelf.cart_at_offset(off))
            .map(|i| (shelf.carts[i].platform, shelf.carts[i].stem.clone()))
            .collect()
    }

    pub fn set_label_jobs(&mut self, jobs: Box<dyn LabelJobs>) {
        let account = self.labels.account().cloned();
        self.labels = Labels::new(jobs, account);
    }

    pub fn labels(&self) -> &Labels {
        &self.labels
    }

    pub fn set_wifi_jobs(&mut self, jobs: Box<dyn WifiJobs>) {
        self.wifi = Wifi::new(jobs);
        self.wifi.start(self.state.wifi);
    }

    pub fn wifi(&self) -> &Wifi {
        &self.wifi
    }

    pub fn wifi_summary(&self) -> Summary {
        self.wifi.summary()
    }

    /// Switches Wi-Fi on or off, from the game's menu.
    pub(crate) fn toggle_wifi(&mut self) {
        let now = self.now();
        self.wifi.set_enabled(!self.wifi.enabled(), now);
        self.state.wifi = self.wifi.enabled();
        self.persist();
    }

    /// Switches Bluetooth on or off, from the game's menu.
    pub(crate) fn toggle_bluetooth(&mut self) {
        let now = self.now();
        self.bluetooth.set_enabled(!self.bluetooth.enabled(), now);
        self.state.bluetooth = self.bluetooth.enabled();
        self.persist();
    }

    /// Where Settings' Update takes updates from.
    pub fn update_channel(&self) -> crate::update::Channel {
        crate::update::Channel::of(self.state.test_updates)
    }

    /// Checks for an update once a boot, quietly, once Wi-Fi has been joined to a network for
    /// 5 s, at boot or after; and says when one is found.
    pub(super) fn check_for_update(&mut self, now: Millis) {
        const SETTLE_MS: Millis = 5_000;
        if !self.update_checked {
            if !self.online() {
                self.update_online_since = None;
            } else {
                let since = *self.update_online_since.get_or_insert(now);
                if now.saturating_sub(since) >= SETTLE_MS {
                    self.update_checked = true;
                    self.updater
                        .check_quietly(self.root.clone(), self.update_channel());
                }
            }
        }
        let found = matches!(
            self.updater.state(),
            crate::update::Update::Available { .. }
        );
        // in Settings the row says so itself
        if found && !self.update_told {
            self.update_told = true;
            if !matches!(self.phase, Phase::Settings { .. }) {
                self.hud
                    .toast(Toast::Update("Update available in Settings"), now);
            }
        }
    }
}
