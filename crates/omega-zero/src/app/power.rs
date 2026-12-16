//! Power: the battery read, the lid's doze and wake, and powering off or restarting, each
//! waiting for the saves to be written first.

use super::*;

impl App {
    pub fn powering_off(&self) -> bool {
        self.powering_off
    }

    pub fn ready_to_power_off(&self) -> bool {
        self.powering_off && self.now() >= self.act_at
    }

    pub fn ready_to_restart(&self) -> bool {
        self.restarting && self.now() >= self.act_at
    }

    pub fn shutting_down(&self) -> bool {
        self.powering_off || self.restarting
    }

    pub fn restarting(&self) -> bool {
        self.restarting
    }

    pub fn restart(&mut self) {
        self.settle_saves();
        crate::card_writer::settle();
        if let Some(power) = &mut self.power {
            power.restart();
        }
    }

    pub fn poweroff(&mut self) {
        self.remember_pick();
        self.write_play_log();
        self.settle_saves();
        crate::card_writer::settle();
        if let Some(power) = &mut self.power {
            power.poweroff();
        }
    }

    pub fn set_power(&mut self, mut power: Power) {
        power.set_backlight(self.state.brightness);
        self.jack = Jack::new(power.headphones());
        let secs = power.now();
        // a clock lost since it was set asks again; first boot's setup asks in its turn
        if matches!(self.phase, Phase::SetClock { .. }) || (secs < CLOCK_FLOOR && !self.in_setup())
        {
            self.phase = clock_screen(secs, 0, false);
            self.slide = None;
        }
        self.power = Some(power);
        self.output = self.output();
        self.hud.set_headphones(self.output.headphones());
        self.battery_at = self.now();
        self.charge_at = self.now();
        self.last_led = None;
    }

    pub fn battery(&self) -> Option<Battery> {
        self.battery
    }

    /// How long a shut lid sleeps before powering off, as Settings > Shelf has it.
    pub fn lid_timeout(&self) -> std::time::Duration {
        std::time::Duration::from_secs(u64::from(self.state.lid_off_min.max(1)) * 60)
    }

    pub(super) fn doze(&mut self) {
        if self.link_active() {
            self.end_link();
        }
        self.close_game_menu();
        self.close_pause_menu();
        self.core_picker = None;
        self.slide = None;
        if matches!(self.phase, Phase::Doze { .. }) {
            return;
        }
        self.flush_resume();
        let cart = match &mut self.phase {
            Phase::Playing { cart } | Phase::Polaroids { cart } => Some(std::mem::take(cart)),
            _ => None,
        };
        // a step of the setup is woken back on, the setup's page and a file on its way with it
        self.setup.dozed_on = (cart.is_none() && self.setup_shown()).then(|| self.phase.clone());
        self.polaroids = None;
        self.phase = Phase::Doze { cart };
        self.dozed_at = self.now();
        self.radio.ask(RadioJob::Cool);
        if let Some(power) = &mut self.power {
            power.on_close();
        }
    }

    pub(super) fn wake(&mut self) {
        let Phase::Doze { cart } = &mut self.phase else {
            return;
        };
        self.phase = match cart.take() {
            Some(cart) => Phase::Playing { cart },
            None => self.setup.dozed_on.take().unwrap_or(Phase::Shelf),
        };
        if let Some(power) = &mut self.power {
            power.on_open();
        }
    }

    pub fn on_doze_timeout(&mut self) {
        if !matches!(self.phase, Phase::Doze { .. }) {
            return;
        }
        self.begin_power_off();
    }

    pub(super) fn power_press(&mut self) {
        if std::mem::take(&mut self.woke_on_press) {
            return;
        }
        match self.phase {
            Phase::Doze { .. } => self.wake(),
            _ => self.doze(),
        }
    }

    /// Powers off once the screen saying so has slid in, ending a link session first. Once the
    /// handheld is going down, either way, nothing changes that.
    /// Holding POWER: the game's resume is made durable, then the handheld powers off, with
    /// the screen saying so. A link under way is ended first.
    pub(crate) fn power_off_now(&mut self) {
        if self.shutting_down() {
            return;
        }
        self.close_pause_menu();
        self.flush_resume();
        self.finish_slide();
        self.begin_power_off();
    }

    /// Restarts at once, as holding POWER powers off: START pressed while it is held.
    pub(crate) fn restart_now(&mut self) {
        if self.shutting_down() {
            return;
        }
        self.close_pause_menu();
        self.flush_resume();
        self.finish_slide();
        if self.link_active() {
            self.end_link();
        }
        self.begin_restart();
    }

    pub(crate) fn begin_power_off(&mut self) {
        if self.shutting_down() {
            return;
        }
        self.remember_pick();
        if self.link_active() {
            self.end_link();
        }
        self.close_game_menu();
        self.powering_off = true;
        self.act_at = self.now() + SHUTDOWN_SHOW_MS;
        self.set_led(LedState::Off);
        self.show_going(PowerChoice::PowerOff);
    }

    /// Restarts once the screen saying so has slid in.
    pub(crate) fn begin_restart(&mut self) {
        if self.shutting_down() {
            return;
        }
        self.remember_pick();
        self.close_game_menu();
        self.restarting = true;
        self.act_at = self.now() + SHUTDOWN_SHOW_MS;
        self.set_led(LedState::Off);
        self.show_going(PowerChoice::Restart);
    }

    pub fn on_battery(&mut self, b: Battery) {
        if b.percent > BATTERY_CRITICAL || self.powering_off {
            return;
        }
        if matches!(b.charge, Charge::Charging | Charge::Full) {
            return;
        }
        self.flush_resume();
        self.begin_power_off();
    }

    /// The shut lid has slept long enough to power off: never while a link is up, nor while a
    /// file is on its way from the setup's page.
    pub(super) fn doze_expired(&self) -> bool {
        if self.link_active() || self.setup_uploading() {
            return false;
        }
        let (Phase::Doze { .. }, Some(power)) = (&self.phase, &self.power) else {
            return false;
        };
        self.now().saturating_sub(self.dozed_at) >= power.timeout().as_millis() as Millis
    }
}
