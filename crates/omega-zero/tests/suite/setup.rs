//! First boot's setup: NETWORK with CONTINUE OFFLINE, the network's time or the clock, HOW TO
//! CONTINUE while online (the setup's page on a phone or a computer, the handheld's own
//! RetroAchievements and ScreenScraper steps, or neither), and the name the handheld goes by;
//! and HOW TO CONTINUE again from Settings' Set Up.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use omega_input::{Action, Btn, Millis};
use omega_store::read_app_state;
use omega_zero::app::{App, Phase};
use omega_zero::label_sync::Account;
use omega_zero::options::{OptionRow, OptionsPage};
use omega_zero::screens::settings::SettingsRow;
use omega_zero::setup_web::Checks;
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

/// Services that take ScreenScraper's user `ss`, and RetroAchievements' none; `scraper` says
/// whether the build has ScreenScraper's key.
struct Fake {
    scraper: bool,
}

impl Checks for Fake {
    fn cheevos(&self, _: &str, _: &str) -> Result<(String, String), String> {
        Err("Invalid User/Password combination.".into())
    }

    fn scraper(&self, account: &Account) -> Result<(), String> {
        match account.user.as_str() {
            "ss" => Ok(()),
            _ => Err("ScreenScraper refused that user name or password".into()),
        }
    }

    fn has_scraper(&self) -> bool {
        self.scraper
    }
}

impl Rig {
    fn first_boot() -> Rig {
        Rig::booted(false)
    }

    /// First boot's setup, or with `clocked` a handheld set up before, its shelf up.
    fn booted(clocked: bool) -> Rig {
        let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
        if clocked {
            // set up before, with Wi-Fi left on
            let mut state = read_app_state(d.path());
            state.clock_set = true;
            state.wifi = true;
            omega_store::write_app_state(d.path(), &state).unwrap();
        }
        let (mut a, _) = app_booting_at(d.path(), CLOCK_IS_SET);
        a.use_setup_checks(Arc::new(Fake { scraper: true }));
        a.use_setup_address("127.0.0.1".parse().unwrap());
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
            key_mgmt: None,
            freq: None,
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

    /// Online on first boot, the clock set by hand: on HOW TO CONTINUE.
    fn go_to_how(&mut self) {
        self.join_wifi();
        self.tick(16);
        self.press(Btn::A);
        assert_eq!(
            self.page(),
            Some(OptionsPage::SetupHow),
            "{:?}",
            self.a.phase()
        );
    }

    /// Ticks until `done` holds, the setup's page and the checks answering on their threads.
    fn tick_until(&mut self, done: impl Fn(&Rig) -> bool) {
        let until = Instant::now() + Duration::from_secs(5);
        while !done(self) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
            self.tick(16);
        }
    }

    /// Settings opened with MENU, the bar on Set Up.
    fn open_settings_on_set_up(&mut self) {
        self.a.apply(Action::QuickMenu);
        self.a.finish_slide();
        for _ in 0..SettingsRow::ALL.len() {
            if self.a.settings_row() == Some(SettingsRow::SetUp) {
                break;
            }
            self.press(Btn::Down);
        }
        assert_eq!(
            self.a.settings_row(),
            Some(SettingsRow::SetUp),
            "{:?}",
            self.a.phase()
        );
    }

    fn note(&self) -> String {
        self.a.options_view().map(|v| v.note).unwrap_or_default()
    }
}

/// A request to the setup's page at `url`, as a browser sends it: the status and the whole
/// answer.
fn ask(method: &str, url: &str, cookie: &str, body: &[u8]) -> (u16, String) {
    let rest = url.strip_prefix("http://").unwrap();
    let (host, path) = rest.split_at(rest.find('/').unwrap());
    let mut s = TcpStream::connect(host).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    write!(
        s,
        "{method} {path} HTTP/1.1\r\nHost: {host}\r\nCookie: {cookie}\r\nContent-Length: {}\r\n\r\n",
        body.len()
    )
    .unwrap();
    s.write_all(body).unwrap();
    let mut out = String::new();
    let _ = s.read_to_string(&mut out);
    (out[9..12].parse().unwrap(), out)
}

/// The pairing cookie the first answer set.
fn cookie_of(answer: &str) -> String {
    answer
        .lines()
        .find_map(|l| l.strip_prefix("Set-Cookie: "))
        .unwrap_or_else(|| panic!("no cookie: {answer}"))
        .split(';')
        .next()
        .unwrap()
        .to_string()
}

/// Whether nothing answers at `url`'s host any more, within a few seconds.
fn gone(url: &str) -> bool {
    let host = url
        .strip_prefix("http://")
        .unwrap()
        .split('/')
        .next()
        .unwrap();
    let until = Instant::now() + Duration::from_secs(5);
    while Instant::now() < until {
        if TcpStream::connect(host).is_err() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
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
    assert_eq!(r.page(), Some(OptionsPage::SetupHow));
    r.press(Btn::Down);
    r.press(Btn::A);
    assert_eq!(r.page(), Some(OptionsPage::SetupCheevos));
    assert_eq!(r.row(), Some(OptionRow::SetupSignIn));
    r.press(Btn::Down);
    r.press(Btn::A);
    assert_eq!(r.page(), Some(OptionsPage::SetupScraper));
    r.press(Btn::Down);
    r.press(Btn::A);
    assert_eq!(r.page(), Some(OptionsPage::SetupName));
}

#[test]
fn sign_in_opens_the_keyboard_for_the_user_name() {
    let mut r = Rig::first_boot();
    r.go_to_how();
    r.press(Btn::Down);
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

#[test]
fn how_to_continue_offers_a_phone_the_handheld_or_skip() {
    let mut r = Rig::first_boot();
    r.go_to_how();
    let view = r.a.options_view().unwrap();
    assert_eq!(view.title, "HOW TO CONTINUE");
    let rows: Vec<OptionRow> = view.lines.iter().map(|l| l.0).collect();
    assert_eq!(
        rows,
        [
            OptionRow::SetupPhone,
            OptionRow::SetupHandheld,
            OptionRow::SetupSkip
        ]
    );
    // no going back on first boot, and only A on the bar
    r.press(Btn::B);
    assert_eq!(r.page(), Some(OptionsPage::SetupHow));
    assert_eq!(
        omega_zero::screens::bar::actions_on(r.a.phase()),
        Some(omega_zero::screens::bar::Actions::Confirm)
    );
    r.press(Btn::Down);
    r.press(Btn::Down);
    r.press(Btn::A);
    assert_eq!(r.page(), Some(OptionsPage::SetupName));
    r.press(Btn::A);
    assert!(matches!(r.a.phase(), Phase::Shelf), "{:?}", r.a.phase());
}

#[test]
fn on_the_handheld_screenscraper_is_checked_before_it_is_kept() {
    let mut r = Rig::first_boot();
    std::fs::create_dir_all(r.d.path().join("Config")).unwrap();
    std::fs::write(
        r.d.path().join("Config/screenscraper.conf"),
        "user=nobody\npassword=old\n",
    )
    .unwrap();
    r.go_to_how();
    r.press(Btn::Down);
    r.press(Btn::A);
    r.press(Btn::Down);
    r.press(Btn::A);
    assert_eq!(r.page(), Some(OptionsPage::SetupScraper));
    // the user typed is refused: the step stays, and says why
    r.press(Btn::A);
    r.press(Btn::Start);
    r.press(Btn::Y);
    r.press(Btn::Start);
    r.tick_until(|r| r.note().contains("refused"));
    assert_eq!(r.page(), Some(OptionsPage::SetupScraper));
    assert!(r.note().contains("refused"), "{}", r.note());
    assert_eq!(
        Account::load(r.d.path()).unwrap().user,
        "nobody",
        "a refused account was kept"
    );
    // `ss`, offered as the user kept, is taken: kept, and on to the name
    std::fs::write(
        r.d.path().join("Config/screenscraper.conf"),
        "user=ss\npassword=old\n",
    )
    .unwrap();
    r.press(Btn::A);
    r.press(Btn::Start);
    r.press(Btn::Y);
    r.press(Btn::Start);
    r.tick_until(|r| r.page() != Some(OptionsPage::SetupScraper));
    assert_eq!(r.page(), Some(OptionsPage::SetupName), "{}", r.note());
    let kept = Account::load(r.d.path()).unwrap();
    assert_eq!((kept.user.as_str(), kept.password.as_str()), ("ss", " "));
}

#[test]
fn a_build_without_screenscrapers_key_has_no_screenscraper_step() {
    let mut r = Rig::first_boot();
    r.a.use_setup_checks(Arc::new(Fake { scraper: false }));
    r.go_to_how();
    r.press(Btn::Down);
    r.press(Btn::A);
    assert_eq!(r.page(), Some(OptionsPage::SetupCheevos));
    r.press(Btn::Down);
    r.press(Btn::A);
    assert_eq!(r.page(), Some(OptionsPage::SetupName));
}

#[test]
fn on_a_phone_the_code_and_the_address_share_one_screen_and_done_moves_on() {
    let mut r = Rig::first_boot();
    r.go_to_how();
    r.press(Btn::A);
    assert_eq!(r.page(), Some(OptionsPage::SetupPhone), "{}", r.note());
    assert_eq!(r.row(), Some(OptionRow::SetupWebDone));
    let view = r.a.options_view().unwrap();
    assert!(view.qr.is_some(), "no QR code");
    let typed = r.a.setup_typed().unwrap().to_string();
    assert!(
        view.web.as_deref().is_some_and(|w| w.contains(&typed)),
        "{view:?}"
    );
    assert_eq!(r.a.option_text(OptionRow::SetupArrived), "NONE YET");
    let url = r.a.setup_url().unwrap().to_string();
    let (status, page) = ask("GET", &url, "", b"");
    assert_eq!(status, 200, "{page}");
    assert!(page.contains("Proto-Zero setup"));
    // the cursor stands only on Done
    r.press(Btn::Up);
    assert_eq!(r.row(), Some(OptionRow::SetupWebDone));
    r.press(Btn::A);
    assert_eq!(r.page(), Some(OptionsPage::SetupName));
    assert!(gone(&url), "the page still answers after Done");
}

#[test]
fn the_pages_im_done_moves_the_handheld_on() {
    let mut r = Rig::first_boot();
    r.go_to_how();
    r.press(Btn::A);
    let url = r.a.setup_url().unwrap().to_string();
    let (_, first) = ask("GET", &url, "", b"");
    let cookie = cookie_of(&first);
    // a game sent from the page shows in the rows
    let body = vec![7u8; 3000];
    let (status, said) = ask(
        "PUT",
        &format!("{url}put?name=Ruby.gba&size=3000&offset=0"),
        &cookie,
        &body,
    );
    assert_eq!(status, 200, "{said}");
    r.tick(16);
    assert_eq!(r.a.option_text(OptionRow::SetupArrived), "1 FILE");
    assert!(r.d.path().join("Games/GBA/Ruby.gba").exists());
    let (status, _) = ask("POST", &format!("{url}done"), &cookie, b"");
    assert_eq!(status, 200);
    r.tick_until(|r| r.page() != Some(OptionsPage::SetupPhone));
    assert_eq!(r.page(), Some(OptionsPage::SetupName));
}

#[test]
fn done_with_a_file_on_its_way_asks_first() {
    let mut r = Rig::first_boot();
    r.go_to_how();
    r.press(Btn::A);
    let url = r.a.setup_url().unwrap().to_string();
    let (_, first) = ask("GET", &url, "", b"");
    let cookie = cookie_of(&first);
    let (status, said) = ask(
        "PUT",
        &format!("{url}put?name=Big.gba&size=9000&offset=0"),
        &cookie,
        &[1u8; 3000],
    );
    assert_eq!(status, 200, "{said}");
    assert!(r.a.setup_uploading());
    r.press(Btn::A);
    assert_eq!(
        r.page(),
        Some(OptionsPage::SetupPhone),
        "left mid-file unasked"
    );
    assert!(r.note().contains("A again"), "{}", r.note());
    r.press(Btn::A);
    assert_eq!(r.page(), Some(OptionsPage::SetupName));
}

#[test]
fn a_shut_lid_wakes_on_the_same_step() {
    let mut r = Rig::first_boot();
    r.a.apply(Action::LidClose);
    r.a.apply(Action::LidOpen);
    assert!(
        matches!(r.a.phase(), Phase::Network(s) if s.setup),
        "{:?}",
        r.a.phase()
    );
    r.go_to_how();
    r.press(Btn::Down);
    r.a.apply(Action::LidClose);
    assert!(matches!(r.a.phase(), Phase::Doze { .. }));
    r.a.apply(Action::LidOpen);
    assert_eq!(r.page(), Some(OptionsPage::SetupHow));
    assert_eq!(r.row(), Some(OptionRow::SetupHandheld));
}

#[test]
fn a_shut_lid_keeps_the_page_and_a_file_on_its_way_holds_off_the_power_off() {
    let mut r = Rig::first_boot();
    r.go_to_how();
    r.press(Btn::A);
    let url = r.a.setup_url().unwrap().to_string();
    let (_, first) = ask("GET", &url, "", b"");
    let cookie = cookie_of(&first);
    ask(
        "PUT",
        &format!("{url}put?name=Big.gba&size=9000&offset=0"),
        &cookie,
        &[1u8; 3000],
    );
    r.a.apply(Action::LidClose);
    // well past the lid's power-off: the file is still on its way
    r.tick(120_000);
    assert!(!r.a.powering_off(), "powered off mid-file");
    let (status, said) = ask(
        "PUT",
        &format!("{url}put?name=Big.gba&size=9000&offset=3000"),
        &cookie,
        &[1u8; 6000],
    );
    assert_eq!(
        status, 200,
        "the page stopped while the lid was shut: {said}"
    );
    r.a.apply(Action::LidOpen);
    assert_eq!(r.page(), Some(OptionsPage::SetupPhone));
    assert_eq!(r.a.setup_url(), Some(url.as_str()));
    assert!(r.d.path().join("Games/GBA/Big.gba").exists());
}

/// A handheld set up before, on its home Wi-Fi, with Settings open on Set Up.
fn settings_on_set_up() -> Rig {
    let mut r = Rig::booted(true);
    r.join_wifi();
    assert!(r.a.settings_rows().contains(&SettingsRow::SetUp));
    r.open_settings_on_set_up();
    r
}

#[test]
fn settings_set_up_opens_how_to_continue_and_b_goes_back() {
    let mut r = settings_on_set_up();
    let rows = r.a.settings_rows();
    let at = |row| rows.iter().position(|r| *r == row).unwrap();
    assert_eq!(at(SettingsRow::SetUp), at(SettingsRow::Network) + 1);
    r.press(Btn::A);
    assert_eq!(r.page(), Some(OptionsPage::SetupHow));
    assert_eq!(
        omega_zero::screens::bar::actions_on(r.a.phase()),
        Some(omega_zero::screens::bar::Actions::Menu),
        "B goes back from Settings: the bar says so"
    );
    r.press(Btn::B);
    assert_eq!(
        r.a.settings_row(),
        Some(SettingsRow::SetUp),
        "{:?}",
        r.a.phase()
    );
    // the handheld's steps: B back a step, Skip back to Settings
    r.press(Btn::A);
    r.press(Btn::Down);
    r.press(Btn::A);
    assert_eq!(r.page(), Some(OptionsPage::SetupCheevos));
    r.press(Btn::B);
    assert_eq!(r.page(), Some(OptionsPage::SetupHow));
    assert_eq!(
        r.row(),
        Some(OptionRow::SetupHandheld),
        "back on another way"
    );
    r.press(Btn::A);
    r.press(Btn::Down);
    r.press(Btn::A);
    assert_eq!(r.page(), Some(OptionsPage::SetupScraper));
    r.press(Btn::Down);
    r.press(Btn::A);
    assert_eq!(
        r.a.settings_row(),
        Some(SettingsRow::SetUp),
        "{:?}",
        r.a.phase()
    );
    assert!(read_app_state(r.d.path()).clock_set);
}

#[test]
fn from_settings_the_phones_done_returns_to_settings() {
    let mut r = settings_on_set_up();
    r.press(Btn::A);
    r.press(Btn::A);
    assert_eq!(r.page(), Some(OptionsPage::SetupPhone), "{}", r.note());
    let url = r.a.setup_url().unwrap().to_string();
    // B goes back to HOW TO CONTINUE, the page stopped
    r.press(Btn::B);
    assert_eq!(r.page(), Some(OptionsPage::SetupHow));
    assert!(gone(&url));
    r.press(Btn::A);
    r.press(Btn::A);
    assert_eq!(
        r.a.settings_row(),
        Some(SettingsRow::SetUp),
        "{:?}",
        r.a.phase()
    );
    assert!(r.a.setup_url().is_none());
}

#[test]
fn from_settings_offline_the_ways_say_to_join_first() {
    let mut r = Rig::booted(true);
    r.open_settings_on_set_up();
    r.press(Btn::A);
    assert_eq!(r.page(), Some(OptionsPage::SetupHow));
    r.press(Btn::A);
    assert_eq!(r.page(), Some(OptionsPage::SetupHow));
    assert!(r.note().contains("Wi-Fi"), "{}", r.note());
    r.press(Btn::Down);
    r.press(Btn::Down);
    r.press(Btn::A);
    assert_eq!(r.a.settings_row(), Some(SettingsRow::SetUp));
}
