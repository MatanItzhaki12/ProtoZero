//! First boot's setup: NETWORK with CONTINUE OFFLINE, the network's time or the clock,
//! RetroAchievements while online, and the name the handheld goes by.

use std::sync::{Arc, Mutex};

use omega_input::{Action, Btn, Millis};
use omega_store::read_app_state;
use omega_zero::app::{App, Phase};
use omega_zero::options::{OptionRow, OptionsPage};
use omega_zero::wifi::{Status, WifiJob, WifiJobs, WifiNews};
use tempfile::TempDir;

use crate::common::{self, app_booting_at, tmp_root_with_carts, CLOCK_IS_SET};

/// A radio that comes up and joins whatever network the test says.
#[derive(Clone, Default)]
struct Radio(Arc<Mutex<Vec<WifiNews>>>);

impl WifiJobs for Radio {
    fn present(&self) -> bool {
        true
    }

    fn ask(&mut self, job: WifiJob) {
        if job == WifiJob::Up {
            self.0.lock().unwrap().push(WifiNews::Started(true));
        }
    }

    fn news(&mut self) -> Vec<WifiNews> {
        std::mem::take(&mut self.0.lock().unwrap())
    }
}

struct Rig {
    d: TempDir,
    a: App,
    radio: Radio,
    now: Millis,
}

impl Rig {
    fn first_boot() -> Rig {
        let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
        let (mut a, _) = app_booting_at(d.path(), CLOCK_IS_SET);
        let radio = Radio::default();
        a.set_wifi_jobs(Box::new(radio.clone()));
        let mut r = Rig {
            d,
            a,
            radio,
            now: 1_000,
        };
        r.tick(16);
        r
    }

    fn tick(&mut self, ms: Millis) {
        self.now += ms;
        self.a.tick_ms(self.now);
        self.a.finish_slide();
    }

    fn press(&mut self, btn: Btn) {
        self.a.apply(Action::GbaDown(btn));
        self.a.apply(Action::GbaUp(btn));
        self.a.finish_slide();
    }

    fn join_wifi(&mut self) {
        self.radio.0.lock().unwrap().push(WifiNews::Status(Status {
            enabled: true,
            state: "COMPLETED".into(),
            ssid: Some(b"Home".to_vec()),
            ip: Some("192.168.1.20".into()),
            rssi: Some(-50),
            mac: None,
            hostname: "rg35xxsp".into(),
            ntp: true,
            ntp_synced: false,
        }));
        self.tick(16);
    }

    fn page(&self) -> Option<OptionsPage> {
        match self.a.phase() {
            Phase::Options(screen) => Some(screen.page),
            _ => None,
        }
    }

    fn row(&self) -> Option<OptionRow> {
        match self.a.phase() {
            Phase::Options(screen) => Some(screen.row),
            _ => None,
        }
    }
}

#[test]
fn first_boot_asks_for_wi_fi_with_it_and_network_time_on() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let a = App::boot(d.path());
    assert!(
        matches!(a.phase(), Phase::Network(s) if s.setup),
        "{:?}",
        a.phase()
    );
    assert!(a.wifi().enabled(), "Wi-Fi was left off");
    assert!(a.wifi().ntp(), "network time was left off");
    let view = match a.phase() {
        Phase::Network(s) => s.clone().view(a.wifi(), false),
        _ => unreachable!(),
    };
    let labels: Vec<_> = view.settings.iter().map(|l| l.label).collect();
    assert_eq!(labels, ["CONTINUE OFFLINE", "WI-FI"]);
    assert_eq!(view.lit, omega_zero::wifi_screen::Lit::Setting(0));
}

#[test]
fn offline_the_clock_then_the_name_lead_to_the_shelf() {
    let mut r = Rig::first_boot();
    common::setup_to_clock(&mut r.a);
    r.press(Btn::A);
    assert_eq!(
        r.page(),
        Some(OptionsPage::SetupName),
        "offline asked for RetroAchievements"
    );
    assert_eq!(
        r.row(),
        Some(OptionRow::SetupDone),
        "A does not keep the name offered"
    );
    assert_eq!(r.a.option_text(OptionRow::OnlineName), "proto-zero");
    assert!(
        !read_app_state(r.d.path()).clock_set,
        "done before the name"
    );
    r.press(Btn::A);
    assert!(matches!(r.a.phase(), Phase::Shelf), "{:?}", r.a.phase());
    let state = read_app_state(r.d.path());
    assert!(state.clock_set);
    assert_eq!(state.online_name, "proto-zero", "the name was not stored");
}

#[test]
fn no_step_of_the_setup_goes_back() {
    let mut r = Rig::first_boot();
    common::setup_to_clock(&mut r.a);
    r.press(Btn::A);
    assert_eq!(r.page(), Some(OptionsPage::SetupName));
    r.press(Btn::B);
    r.a.apply(Action::QuickMenu);
    assert_eq!(r.page(), Some(OptionsPage::SetupName), "{:?}", r.a.phase());
}

#[test]
fn online_the_time_is_waited_for_then_retroachievements_can_be_skipped() {
    let mut r = Rig::first_boot();
    r.join_wifi();
    // off the handheld the network's time never comes: the clock asks at once
    r.tick(16);
    assert!(
        matches!(
            r.a.phase(),
            Phase::SetClock {
                from_menu: false,
                ..
            }
        ),
        "{:?}",
        r.a.phase()
    );
    r.press(Btn::A);
    assert_eq!(r.page(), Some(OptionsPage::SetupCheevos));
    assert_eq!(r.row(), Some(OptionRow::SetupSignIn));
    r.press(Btn::Down);
    r.press(Btn::A);
    assert_eq!(r.page(), Some(OptionsPage::SetupName));
}

#[test]
fn sign_in_opens_the_keyboard_for_the_user_name() {
    let mut r = Rig::first_boot();
    r.join_wifi();
    r.tick(16);
    r.press(Btn::A);
    assert_eq!(r.page(), Some(OptionsPage::SetupCheevos));
    r.press(Btn::A);
    assert!(
        matches!(r.a.phase(), Phase::Options(s) if s.typing.is_some()),
        "Sign In opened no keyboard: {:?}",
        r.a.phase()
    );
    // B on the empty user name puts the keyboard away, back on the step
    r.press(Btn::B);
    assert_eq!(r.page(), Some(OptionsPage::SetupCheevos));
}

#[test]
fn a_name_typed_is_the_one_kept() {
    let mut r = Rig::first_boot();
    common::setup_to_clock(&mut r.a);
    r.press(Btn::A);
    r.press(Btn::Up);
    assert_eq!(r.row(), Some(OptionRow::OnlineName));
    r.press(Btn::A);
    assert!(matches!(r.a.phase(), Phase::Options(s) if s.typing.is_some()));
    // the name offered is typed already: one letter off it, and done
    r.press(Btn::B);
    r.press(Btn::Start);
    r.press(Btn::Down);
    r.press(Btn::A);
    assert!(matches!(r.a.phase(), Phase::Shelf), "{:?}", r.a.phase());
    assert_eq!(read_app_state(r.d.path()).online_name, "proto-zer");
}

#[test]
fn first_boot_network_has_no_info_panels_and_y_opens_none() {
    let mut r = Rig::first_boot();
    r.press(Btn::Down);
    assert!(
        matches!(r.a.phase(), Phase::Network(s) if s.sel == omega_zero::wifi_screen::Sel::Wifi),
        "{:?}",
        r.a.phase()
    );
    r.press(Btn::Y);
    assert!(
        matches!(r.a.phase(), Phase::Network(s) if s.setup),
        "Y left first boot's NETWORK: {:?}",
        r.a.phase()
    );
    assert!(r.a.bar_hints(r.a.phase()).iter().all(|h| h.word != "INFO"));
}

#[test]
fn the_setup_bar_offers_only_confirm() {
    let r = Rig::first_boot();
    assert_eq!(
        omega_zero::screens::bar::actions_on(r.a.phase()),
        Some(omega_zero::screens::bar::Actions::Confirm)
    );
}
