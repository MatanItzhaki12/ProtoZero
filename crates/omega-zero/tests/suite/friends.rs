//! The friends list: START and MENU opening it, Settings › Friends, two handhelds befriending
//! each other through one relay, and START on the shelf picking the core only as it is let go.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use omega_friends::memory::MemoryRelay;
use omega_input::{Action, Btn, Millis};
use omega_store::{read_app_state, write_app_state, AppState};
use omega_ui::SettingsRow;
use omega_zero::app::{App, Phase};
use omega_zero::options::{OptionRow, OptionsPage};
use omega_zero::wifi::{Status, WifiJob, WifiJobs, WifiNews};
use tempfile::TempDir;

use crate::common::{app_booting_at, tmp_root_with_carts, CLOCK_IS_SET};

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

struct Handheld {
    d: TempDir,
    a: App,
    now: Millis,
}

impl Handheld {
    /// A handheld called `name` on its shelf, Wi-Fi joined, its friends on `relay`.
    fn on(name: &str, relay: &MemoryRelay) -> Handheld {
        Handheld::with(name, relay, AppState::default())
    }

    /// The same, from a card whose state is otherwise `state`.
    fn with(name: &str, relay: &MemoryRelay, state: AppState) -> Handheld {
        let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
        write_app_state(
            d.path(),
            &AppState {
                clock_set: true,
                wifi: true,
                online_name: name.into(),
                ..state
            },
        )
        .unwrap();
        let (mut a, _) = app_booting_at(d.path(), CLOCK_IS_SET);
        let radio = Radio::default();
        a.set_wifi_jobs(Box::new(radio.clone()));
        radio.0.lock().unwrap().push(WifiNews::Status(Status {
            enabled: true,
            state: "COMPLETED".into(),
            ssid: Some(b"Home".to_vec()),
            ip: Some("192.168.1.20".into()),
            mac: None,
            rssi: Some(-50),
            hostname: "rg35xxsp".into(),
            ntp: true,
            ntp_synced: true,
            key_mgmt: None,
            freq: None,
        }));
        a.use_friends_relay(relay.clone());
        let mut h = Handheld { d, a, now: 1_000 };
        h.tick();
        assert!(matches!(h.a.phase(), Phase::Shelf), "{:?}", h.a.phase());
        h
    }

    fn tick(&mut self) {
        self.now += 16;
        self.a.tick_ms(self.now);
    }

    fn press(&mut self, btn: Btn) {
        self.a.apply(Action::GbaDown(btn));
        self.a.apply(Action::GbaUp(btn));
    }

    /// Settings › Friends, from the shelf.
    fn open_friends_settings(&mut self) {
        self.a.apply(Action::QuickMenu);
        while self.a.settings_row() != Some(SettingsRow::Friends) {
            self.press(Btn::Down);
        }
        self.press(Btn::A);
        self.a.finish_slide();
        assert!(
            matches!(self.a.phase(), Phase::Options(s) if s.page == OptionsPage::Friends),
            "{:?}",
            self.a.phase()
        );
    }

    fn code(&self) -> String {
        self.a.friend_code().expect("friends is off").to_string()
    }

    fn rows(&self) -> Vec<OptionRow> {
        let view = self.a.friends_view().expect("the friends list is not up");
        view.lines.iter().map(|(row, ..)| *row).collect()
    }
}

/// Both handhelds ticked until `done` holds of them, or five seconds have gone.
fn until(
    a: &mut Handheld,
    b: &mut Handheld,
    what: &str,
    done: impl Fn(&Handheld, &Handheld) -> bool,
) {
    let start = Instant::now();
    while !done(a, b) {
        assert!(start.elapsed() < Duration::from_secs(5), "never: {what}");
        a.tick();
        b.tick();
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn start_and_menu_open_the_list_and_b_puts_it_away() {
    let relay = MemoryRelay::new();
    let mut h = Handheld::on("Dana", &relay);
    h.a.apply(Action::Friends);
    let view = h.a.friends_view().expect("the list did not come up");
    assert_eq!(view.title, "FRIENDS");
    assert_eq!(h.rows(), [OptionRow::FriendAdd]);
    assert!(
        view.note.contains(&h.code()),
        "Add Friend does not say the code: {}",
        view.note
    );
    // the shelf under it takes no press while it is up
    h.press(Btn::Right);
    assert!(h.a.friends_view().is_some());
    h.press(Btn::B);
    assert!(h.a.friends_view().is_none(), "B left the list up");
    h.a.apply(Action::Friends);
    h.a.apply(Action::Friends);
    assert!(
        h.a.friends_view().is_none(),
        "the chord again left the list up"
    );
}

#[test]
fn a_code_typed_on_one_handheld_and_accepted_on_the_other_makes_friends_of_both() {
    let relay = MemoryRelay::new();
    let mut dana = Handheld::on("Dana", &relay);
    let mut sam = Handheld::on("Sam", &relay);
    until(&mut dana, &mut sam, "both online", |d, s| {
        d.a.friend_list().connected && s.a.friend_list().connected
    });

    dana.a.apply(Action::Friends);
    let code = sam.code();
    dana.a.add_friend(&code);
    until(&mut dana, &mut sam, "Sam asked", |_, s| {
        !s.a.friend_list().requests.is_empty()
    });
    assert_eq!(sam.a.friend_list().requests[0].name, "Dana");
    assert_eq!(sam.a.friend_note_text(), Some("Dana wants to be friends"));

    sam.a.apply(Action::Friends);
    assert_eq!(
        sam.rows(),
        [OptionRow::FriendAdd, OptionRow::FriendRequest(0)]
    );
    sam.press(Btn::Down);
    sam.press(Btn::A);
    until(&mut dana, &mut sam, "friends both ways", |d, s| {
        d.a.friend_list().friends.len() == 1 && s.a.friend_list().friends.len() == 1
    });
    assert_eq!(dana.a.friend_list().friends[0].name, "Sam");
    assert_eq!(sam.a.friend_list().friends[0].name, "Dana");

    // A on the friend opens their panel; Remove asks first, and B keeps them
    sam.press(Btn::Down);
    sam.press(Btn::A);
    let rows = sam.rows();
    assert!(rows.contains(&OptionRow::FriendRemove), "{rows:?}");
    let at = rows
        .iter()
        .position(|r| *r == OptionRow::FriendRemove)
        .unwrap();
    for _ in 0..at {
        sam.press(Btn::Down);
    }
    sam.press(Btn::A);
    assert_eq!(sam.a.friends_question().as_deref(), Some("Remove Dana?"));
    sam.press(Btn::B);
    assert_eq!(sam.a.friends_question(), None);
    assert_eq!(sam.a.friend_list().friends.len(), 1, "B removed them");
}

#[test]
fn settings_has_friends_and_turning_it_off_stops_it() {
    let relay = MemoryRelay::new();
    let mut h = Handheld::on("Dana", &relay);
    let code = h.code();
    h.open_friends_settings();
    assert_eq!(h.a.option_text(OptionRow::OnlineName), "Dana");
    assert_eq!(h.a.option_text(OptionRow::FriendCode), code);
    assert_eq!(h.a.option_text(OptionRow::FriendsOn), "ON");
    h.press(Btn::Right);
    assert_eq!(h.a.option_text(OptionRow::FriendsOn), "OFF");
    assert_eq!(h.a.friend_code(), None, "friends went on running");
    assert!(!read_app_state(h.d.path()).friends);
    h.press(Btn::Right);
    assert_eq!(
        h.a.friend_code(),
        Some(code.as_str()),
        "friends came back with another code"
    );
}

#[test]
fn start_on_the_shelf_picks_the_core_as_it_is_let_go() {
    let relay = MemoryRelay::new();
    let mut h = Handheld::on("Dana", &relay);
    h.a.apply(Action::GbaDown(Btn::Start));
    assert!(
        h.a.core_picker().is_none(),
        "the core picker opened on the press"
    );
    h.a.apply(Action::GbaUp(Btn::Start));
    assert!(
        h.a.core_picker().is_some(),
        "letting START go opened no core picker"
    );
}

#[test]
fn start_held_through_another_button_picks_no_core() {
    let relay = MemoryRelay::new();
    let mut h = Handheld::on("Dana", &relay);
    h.a.apply(Action::GbaDown(Btn::Start));
    h.a.apply(Action::GbaDown(Btn::L1));
    h.a.apply(Action::GbaUp(Btn::L1));
    h.a.apply(Action::GbaUp(Btn::Start));
    assert!(
        h.a.core_picker().is_none(),
        "START as part of a chord picked the core"
    );
    // START and MENU together are the friends list, and pick no core either
    h.a.apply(Action::GbaDown(Btn::Start));
    h.a.apply(Action::Friends);
    h.a.apply(Action::GbaUp(Btn::Start));
    assert!(h.a.core_picker().is_none());
    assert!(h.a.friends_view().is_some());
}

#[test]
fn with_toasts_off_a_request_comes_with_no_toast() {
    let relay = MemoryRelay::new();
    let mut dana = Handheld::on("Dana", &relay);
    let mut sam = Handheld::with(
        "Sam",
        &relay,
        AppState {
            friend_toasts: false,
            ..AppState::default()
        },
    );
    until(&mut dana, &mut sam, "both online", |d, s| {
        d.a.friend_list().connected && s.a.friend_list().connected
    });
    let code = sam.code();
    dana.a.add_friend(&code);
    until(&mut dana, &mut sam, "Sam asked", |_, s| {
        !s.a.friend_list().requests.is_empty()
    });
    sam.tick();
    assert_eq!(sam.a.friend_note_text(), None, "a toast with toasts off");
}

#[test]
fn what_friends_see_is_kept_with_the_settings() {
    let relay = MemoryRelay::new();
    let mut h = Handheld::on("Dana", &relay);
    h.open_friends_settings();
    for row in [
        OptionRow::FriendsOnline,
        OptionRow::FriendsGame,
        OptionRow::FriendToasts,
    ] {
        while !matches!(h.a.phase(), Phase::Options(s) if s.row == row) {
            h.press(Btn::Down);
        }
        h.press(Btn::Right);
    }
    let state = read_app_state(h.d.path());
    assert!(!state.friends_online && !state.friends_game && !state.friend_toasts);
    assert_eq!(h.a.option_text(OptionRow::FriendsOnline), "OFF");
}

#[test]
fn the_old_default_name_becomes_the_new_one_and_a_chosen_name_stays() {
    let relay = MemoryRelay::new();
    let kept = Handheld::on("omega-zero", &relay);
    assert_eq!(kept.a.online_name(), "proto-zero");
    let chosen = Handheld::on("Matan", &relay);
    assert_eq!(chosen.a.online_name(), "Matan");
}
