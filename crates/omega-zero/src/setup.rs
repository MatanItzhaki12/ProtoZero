//! First boot: Wi-Fi, the date and time, how to go on, and the handheld's name, before the
//! shelf.
//!
//! NETWORK comes up first, with Wi-Fi and network time on and CONTINUE OFFLINE above the
//! networks. A network joined, DATE & TIME waits up to `TIME_WAIT_MS` for the network to give
//! the time and the zone (`net_time`) and skips the clock when it does; otherwise, and offline,
//! the clock asks. Online, HOW TO CONTINUE offers three ways on:
//!
//! - On a Phone or Computer: PHONE OR COMPUTER shows a QR code and the address of the setup's
//!   page (setup_web/), which sends games, BIOS files and keys and signs in from a bigger
//!   screen, with what it has sent under them and Done (setup_phone.rs).
//! - On This Handheld: RETROACHIEVEMENTS offers to sign in or skip, then SCREENSCRAPER does the
//!   same for Cart Labels, its account checked with ScreenScraper before it is kept. A build
//!   without ScreenScraper's key has no SCREENSCRAPER step.
//! - Skip.
//!
//! Last, YOUR NAME keeps the name the handheld goes by, the RetroAchievements user's or
//! proto-zero, or another typed: it is stored once, for online rooms and friends alike.
//! Offline, the clock leads straight to YOUR NAME.
//!
//! Settings' Set Up opens HOW TO CONTINUE again later: there B goes back, a step at a time, and
//! Done or Skip return to Settings. On first boot no step goes back, and every one can be
//! skipped.
//!
//! The steps after NETWORK are option panels (`OptionsPage::is_setup`), so they draw, and type,
//! as any panel does. The setup is done once the state says the clock is set. A lid shut on a
//! step wakes back on it (app/power.rs).

use std::net::IpAddr;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;

use omega_input::{Action, Btn, Millis};

use crate::app::{App, Phase};
use crate::hint::Qr;
use crate::label_sync::Account;
use crate::nav::Dir;
use crate::net_time::{Looked, Lookup, NetTime};
use crate::options::{OptionRow, OptionsPage, OptionsScreen, Step};
use crate::screens::clock::clock_screen;
use crate::screens::settings::SettingsRow;
use crate::setup_web::{Checks, LiveChecks, SetupWeb};
use crate::wifi_screen::WifiScreen;

/// How long DATE & TIME waits for the network's time before the clock asks.
pub const TIME_WAIT_MS: Millis = 10_000;

/// Where the setup's steps stand, beyond the panel showing.
#[derive(Default)]
pub struct SetupState {
    /// HOW TO CONTINUE was opened from Settings' Set Up: B goes back, and Done and Skip return
    /// to Settings.
    pub(crate) from_settings: bool,
    /// The setup's page, while PHONE OR COMPUTER shows its QR code.
    pub(crate) web: Option<SetupWeb>,
    pub(crate) qr: Option<Qr>,
    /// Done or B was pressed with a file on its way, and asked about: the next press leaves.
    pub(crate) leaving: bool,
    /// Sign In on RETROACHIEVEMENTS opened the keyboard: a sign-in that goes through moves on.
    pub(crate) awaiting_cheevos: bool,
    /// SCREENSCRAPER's account, being checked with ScreenScraper.
    pub(crate) scraper: Option<Receiver<Result<Account, String>>>,
    /// Why the last step refused, for its note.
    pub(crate) said: Option<String>,
    /// What checks a sign-in: the services themselves unless a test says otherwise.
    pub(crate) checks: Option<Arc<dyn Checks>>,
    /// The address the setup's page is served at, as though on the Wi-Fi: for tests.
    pub(crate) address: Option<IpAddr>,
    /// The step the lid was shut on, to wake back on.
    pub(crate) dozed_on: Option<Phase>,
    /// The setup's page again, served from ADD PROD.KEYS while it shows, and its QR code.
    pub(crate) keys_web: Option<SetupWeb>,
    pub(crate) keys_qr: Option<Qr>,
    /// Why ADD PROD.KEYS could not serve the page, for its note.
    pub(crate) keys_said: Option<String>,
    /// How many files the page had put in place when BIOS/'s `prod.keys` was last checked, and
    /// whether it held the keys then: checked as files arrive, not each frame.
    pub(crate) keys_arrived: usize,
    pub(crate) keys_ok: bool,
}

impl App {
    /// First boot's setup is under way: the clock has not been set yet.
    pub fn in_setup(&self) -> bool {
        !self.state.clock_set
    }

    /// One of the setup's steps is up: on first boot, or opened from Settings.
    pub fn setup_shown(&self) -> bool {
        self.in_setup() || self.setup.from_settings
    }

    /// Checks sign-ins with `checks` rather than the services themselves: for tests.
    pub fn use_setup_checks(&mut self, checks: Arc<dyn Checks>) {
        self.setup.checks = Some(checks);
    }

    /// Serves the setup's page at `ip`, as though the handheld were on the Wi-Fi: for tests.
    pub fn use_setup_address(&mut self, ip: IpAddr) {
        self.setup.address = Some(ip);
    }

    pub(crate) fn setup_checks(&self) -> Arc<dyn Checks> {
        self.setup
            .checks
            .clone()
            .unwrap_or_else(|| Arc::new(LiveChecks))
    }

    /// The setup's first step: NETWORK, with Wi-Fi and network time on, or the clock where
    /// the handheld has no Wi-Fi.
    pub(crate) fn begin_setup(&mut self) {
        if !self.wifi.present() {
            self.phase = clock_screen(self.utc_secs(), self.state.utc_offset_min, false);
            return;
        }
        let now = self.now();
        self.wifi.set_enabled(true, now);
        self.wifi.set_ntp(true);
        self.state.wifi = true;
        self.phase = Phase::Network(WifiScreen::for_setup());
    }

    /// CONTINUE OFFLINE: the clock asks.
    pub(crate) fn setup_offline(&mut self) {
        self.setup_clock(Dir::Deeper);
    }

    fn setup_clock(&mut self, dir: Dir) {
        self.setup_time = None;
        let to = clock_screen(self.utc_secs(), self.state.utc_offset_min, false);
        self.go(to, dir);
    }

    /// Settings' Set Up: HOW TO CONTINUE, from which B goes back to Settings.
    pub(crate) fn open_setup_from_settings(&mut self) {
        self.setup.from_settings = true;
        self.setup.said = None;
        self.open_setup(OptionsPage::SetupHow);
    }

    /// Each frame of the setup: a network joined moves it on to the time, the network's time
    /// waited for, a sign-in that went through moves it on, and the setup's page followed.
    pub(crate) fn tick_setup(&mut self, now: Millis) {
        if !self.setup_shown() {
            return;
        }
        match &self.phase {
            Phase::Network(screen)
                if screen.setup && screen.typing.is_none() && self.online() && self.in_setup() =>
            {
                self.setup_time = Some((Lookup::start(), now));
                self.open_setup(OptionsPage::SetupTime);
            }
            Phase::Options(screen) if screen.page == OptionsPage::SetupTime => {
                self.wait_for_time(now);
            }
            Phase::Options(screen)
                if screen.page == OptionsPage::SetupCheevos
                    && screen.typing.is_none()
                    && self.setup.awaiting_cheevos
                    && self.cheevos.signed_in.is_some() =>
            {
                self.after_cheevos();
            }
            _ => {}
        }
        self.tick_scraper_check();
        self.tick_setup_web();
    }

    /// One of the setup's panels, on its first row; on YOUR NAME, on Continue, so A keeps the
    /// name offered.
    pub(crate) fn open_setup(&mut self, page: OptionsPage) {
        self.open_setup_going(page, Dir::Deeper);
    }

    pub(crate) fn open_setup_going(&mut self, page: OptionsPage, dir: Dir) {
        let row = match page {
            OptionsPage::SetupName => OptionRow::SetupDone,
            OptionsPage::SetupPhone => OptionRow::SetupWebDone,
            _ => OptionsScreen::new(page).row,
        };
        self.open_setup_on(page, row, dir);
    }

    /// One of the setup's panels with the cursor on `row`: HOW TO CONTINUE gone back to, on
    /// the way it was left by.
    pub(crate) fn open_setup_on(&mut self, page: OptionsPage, row: OptionRow, dir: Dir) {
        let mut screen = OptionsScreen::new(page);
        screen.back = self.setup.from_settings;
        screen.row = row;
        self.go(Phase::Options(screen), dir);
    }

    /// DATE & TIME's wait: the network's time and zone taken when they come, the clock asked
    /// for when they do not in time.
    fn wait_for_time(&mut self, now: Millis) {
        let looked = match &self.setup_time {
            Some((lookup, since)) => match lookup.poll() {
                Looked::Waiting if now.saturating_sub(*since) >= TIME_WAIT_MS => Looked::Failed,
                looked => looked,
            },
            None => Looked::Failed,
        };
        match looked {
            Looked::Waiting => {}
            Looked::Found(time) => {
                self.setup_time = None;
                self.take_net_time(time);
                self.after_clock();
            }
            Looked::Failed => self.setup_clock(Dir::Deeper),
        }
    }

    /// The network's time and zone kept: the clock set from it unless network time already
    /// has, and the zone followed.
    fn take_net_time(&mut self, time: NetTime) {
        if !self.wifi.status().ntp_synced {
            if let Some(power) = &mut self.power {
                power.set_clock(time.utc);
            }
        }
        self.state.utc_offset_min = time.offset_min;
        crate::time_zone::follow(time.offset_min);
        self.persist();
    }

    /// The clock set, by the network or by hand: HOW TO CONTINUE online, YOUR NAME offline.
    pub(crate) fn after_clock(&mut self) {
        match self.online() {
            true => self.open_setup(OptionsPage::SetupHow),
            false => self.open_setup(OptionsPage::SetupName),
        }
    }

    /// A press on one of the setup's panels. On first boot nothing goes back; from Settings B
    /// goes back a step.
    pub(crate) fn setup_press(&mut self, row: OptionRow, action: Action) {
        let Phase::Options(screen) = &self.phase else {
            return;
        };
        let page = screen.page;
        match action {
            Action::GbaDown(Btn::B) | Action::QuickMenu => return self.setup_back(page),
            Action::GbaDown(Btn::Y) if page == OptionsPage::SetupPhone => {
                return self.admit_device();
            }
            Action::GbaDown(Btn::A) => {}
            _ => return,
        }
        match (page, row) {
            (_, OptionRow::SetupSignIn) => {
                self.setup.awaiting_cheevos = true;
                self.open_sign_in();
            }
            (OptionsPage::SetupCheevos, OptionRow::SetupSkip) => self.after_cheevos(),
            (_, OptionRow::SetupPhone) => self.open_setup_phone(),
            (_, OptionRow::SetupHandheld) => match self.online() {
                true => {
                    self.setup.said = None;
                    self.open_setup(OptionsPage::SetupCheevos);
                }
                false => self.setup_refused("Join a Wi-Fi network first: Settings, then Network"),
            },
            (_, OptionRow::SetupSkip) => self.end_setup_ways(),
            (_, OptionRow::SetupScraperSignIn) if self.setup.scraper.is_some() => self.refuse(),
            (_, OptionRow::SetupScraperSignIn) => {
                self.setup.said = None;
                let user = self
                    .root
                    .as_deref()
                    .and_then(Account::load)
                    .map(|a| a.user)
                    .unwrap_or_default();
                self.open_typing(Step::ScraperUser, user);
            }
            (_, OptionRow::SetupWebDone) => self.leave_setup_phone(false),
            (_, OptionRow::OnlineName) => self.open_online_name(),
            (_, OptionRow::SetupDone) => self.finish_setup(),
            _ => {}
        }
    }

    /// A step refused, and why, in its note.
    pub(crate) fn setup_refused(&mut self, why: &str) {
        self.setup.said = Some(why.to_string());
        self.refuse();
    }

    /// B on a step: from Settings, back a step, and from HOW TO CONTINUE back to Settings. On
    /// first boot, nothing.
    fn setup_back(&mut self, page: OptionsPage) {
        if !self.setup.from_settings {
            return;
        }
        self.setup.said = None;
        match page {
            OptionsPage::SetupHow => self.end_setup_ways(),
            OptionsPage::SetupPhone => self.leave_setup_phone(true),
            _ => {
                self.setup.awaiting_cheevos = false;
                self.open_setup_on(OptionsPage::SetupHow, OptionRow::SetupHandheld, Dir::Back);
            }
        }
    }

    /// RETROACHIEVEMENTS signed in or skipped: SCREENSCRAPER where this build can sign in to
    /// it, else the end of HOW TO CONTINUE's ways.
    fn after_cheevos(&mut self) {
        self.setup.awaiting_cheevos = false;
        match self.setup_checks().has_scraper() {
            true => self.open_setup(OptionsPage::SetupScraper),
            false => self.end_setup_ways(),
        }
    }

    /// The end of whichever way HOW TO CONTINUE took: YOUR NAME on first boot, Settings from
    /// Settings.
    pub(crate) fn end_setup_ways(&mut self) {
        self.setup.web = None;
        self.setup.qr = None;
        self.setup.leaving = false;
        self.setup.said = None;
        self.setup.awaiting_cheevos = false;
        match self.setup.from_settings {
            true => {
                self.setup.from_settings = false;
                self.go(
                    Phase::Settings {
                        row: SettingsRow::SetUp,
                    },
                    Dir::Back,
                );
            }
            false => self.open_setup(OptionsPage::SetupName),
        }
    }

    /// SCREENSCRAPER's user name and password: checked with ScreenScraper on a thread of its
    /// own, kept only once it takes them.
    pub(crate) fn check_scraper(&mut self, user: String, password: String) {
        let checks = self.setup_checks();
        let (tx, rx) = channel();
        let account = Account { user, password };
        let spawned = std::thread::Builder::new()
            .name("omega-scraper-check".into())
            .spawn(move || {
                let _ = tx.send(checks.scraper(&account).map(|()| account));
            });
        match spawned {
            Ok(_) => {
                self.setup.said = None;
                self.setup.scraper = Some(rx);
            }
            Err(_) => self.setup_refused("Could not check the account"),
        }
    }

    /// ScreenScraper's answer: the account kept for Cart Labels and the step done, or why not.
    fn tick_scraper_check(&mut self) {
        let Some(rx) = &self.setup.scraper else {
            return;
        };
        let answer = match rx.try_recv() {
            Ok(answer) => answer,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                Err("Could not check the account".to_string())
            }
        };
        self.setup.scraper = None;
        match answer {
            Ok(account) => {
                let root = self.root.clone();
                self.labels.sign_in(account, root.as_deref());
                let on_step =
                    matches!(&self.phase, Phase::Options(s) if s.page == OptionsPage::SetupScraper);
                if on_step {
                    self.end_setup_ways();
                }
            }
            Err(why) => self.setup_refused(&why),
        }
    }

    /// YOUR NAME's Continue: the name stored, the clock taken as set, and the shelf.
    fn finish_setup(&mut self) {
        if self.state.online_name.is_empty() {
            self.state.online_name = omega_store::online_name(&self.online_name());
        }
        self.state.clock_set = true;
        self.persist();
        self.start();
    }
}
