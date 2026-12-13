//! The default core for a system with more than one, and the games switched to another of
//! their own, counted and switched back as the default changes.

use super::*;

impl App {
    /// `platform`'s default core, as Settings set it.
    pub fn default_core(&self, platform: Platform) -> Core {
        match &self.root {
            Some(root) => omega_store::default_core(root, platform),
            None => Core::default_for(platform),
        }
    }

    /// Steps `platform`'s default core on to the next that runs it.
    pub(super) fn step_default_core(&mut self, platform: Platform, right: bool) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let to = step(
            Core::for_platform(platform),
            self.default_core(platform),
            right,
        );
        if let Err(e) = omega_store::write_default_core(&root, platform, to) {
            crate::log!("core: could not write default_core.ini: {e}");
        }
        self.count_switched_games();
    }

    /// How many of `platform`'s games run on a core other than its default, switched by hand,
    /// as last counted.
    pub fn switched_games(&self, platform: Platform) -> usize {
        self.switched
            .iter()
            .find(|(p, _)| *p == platform)
            .map_or(0, |(_, stems)| stems.len())
    }

    /// Counts each system's games switched off its default by hand: on opening EMULATORS and
    /// after each change there, not each frame, since it reads the card.
    pub(crate) fn count_switched_games(&mut self) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let picked = omega_store::read_selected_cores(&root);
        self.switched = EMULATOR_SYSTEMS
            .into_iter()
            .map(|platform| {
                let default = omega_store::default_core(&root, platform);
                let stems = self
                    .carts()
                    .filter(|c| c.platform == platform)
                    .filter(|c| {
                        picked
                            .get(&c.stem)
                            .is_some_and(|core| core.runs(platform) && *core != default)
                    })
                    .map(|c| c.stem.clone())
                    .collect();
                (platform, stems)
            })
            .collect();
    }

    /// A on a Switched row: every one of `platform`'s games switched by hand runs on its
    /// default again.
    pub(super) fn unswitch_games(&mut self, platform: Platform) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let stems: Vec<String> = self
            .switched
            .iter()
            .find(|(p, _)| *p == platform)
            .map(|(_, stems)| stems.clone())
            .unwrap_or_default();
        if stems.is_empty() {
            return self.refuse();
        }
        for stem in &stems {
            if let Err(e) = omega_store::clear_selected_core(&root, stem) {
                crate::log!("core: could not write selected_core.ini: {e}");
            }
        }
        self.count_switched_games();
        let text = match stems.len() {
            1 => "1 game on the default".to_string(),
            n => format!("{n} games on the default"),
        };
        self.hud.toast(
            Toast::Emulator(Box::leak(text.into_boxed_str())),
            self.now(),
        );
    }
}
