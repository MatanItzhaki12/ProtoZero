use crate::common;

use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::sync::Arc;
use std::time::{Duration, Instant};

use omega_input::{Action, Btn, Millis, RawEvent};
use omega_retro::{ButtonMask, LinkChannel};
use omega_store::{write_app_state, AppState, Core, Platform};
use omega_ui::kit::action::Side;
use omega_ui::{out_h, out_w, Draw, TexId, Toast, SPRITE_PX};
use omega_zero::app::{
    App, GameMenu, LinkRow, Phase, LINKED_HOLD_MS, LINK_LOST_MS, UNPLUG_HOLD_MS,
};
use omega_zero::emu::{CoreState, EmuHandle, Speed};
use omega_zero::link_kind::LinkKind;
use omega_zero::link_net::{Cancel, TcpLink};
use omega_zero::link_radio::{LinkRole, RadioJob, RadioJobs};
use omega_zero::link_screen::{LinkActions, LinkField, LinkView, CHANGE};
use omega_zero::link_start::{LinkFail, LinkStarter, LinkStep};
use omega_zero::list_view::RowValue;
use omega_zero::persist::{self, Snapshot};
use omega_zero::screens::lone::Lone;
use omega_zero::session::Session;
use tempfile::TempDir;

const BAIL: Duration = Duration::from_secs(5);

/// A game being played. Any A on its link screen opens a real link on the link port, which
/// a test running beside this one would reach, so the port is held for the whole test.
fn playing_on(core: Core) -> (App, TempDir) {
    common::hold_link_port();
    let d = common::tmp_root_with_carts(&["Emerald", "Zzz"]);
    common::write_retail_header(&d, "Emerald", "POKEMON RUBY", "AXVE");
    let mut app = common::boot(d.path());
    app.apply(Action::Insert);
    app.set_core(core);
    app.on_core_ready();
    for _ in 0..120 {
        app.update(1.0 / 60.0);
    }
    assert!(matches!(app.phase(), Phase::Playing { .. }), "never seated");
    (app, d)
}

fn fake_starter(
    socket: impl FnMut(u16, &Cancel) -> io::Result<TcpLink> + Send + 'static,
) -> LinkStarter {
    LinkStarter::spawn_with(
        Box::new(|_, _| Ok(())),
        Box::new(|| {}),
        LinkRole::Host,
        0,
        Box::new(socket),
    )
}

fn io_err(kind: io::ErrorKind) -> io::Error {
    io::Error::new(kind, "from a test")
}

fn settle(app: &mut App) {
    let deadline = Instant::now() + BAIL;
    while matches!(app.game_menu(), Some(GameMenu::Working { .. })) {
        app.update(1.0 / 60.0);
        std::thread::sleep(Duration::from_millis(1));
        assert!(Instant::now() < deadline, "the overlay never left Working");
    }
}

#[test]
fn select_and_menu_open_the_link_screen_on_host() {
    let (mut app, _d) = playing_on(Core::Gpsp);
    app.apply(Action::GameMenu);
    assert_eq!(app.game_menu(), Some(GameMenu::Pick(LinkRow::Host)));
    assert!(matches!(app.phase(), Phase::Playing { .. }));
}

#[test]
fn the_link_screen_opens_under_mgba_on_its_own_cable() {
    let (mut app, _d) = playing_on(Core::Mgba);
    app.apply(Action::GameMenu);
    assert_eq!(
        app.game_menu(),
        Some(GameMenu::Pick(LinkRow::Host)),
        "mGBA did not offer the link it carries"
    );
    assert_eq!(
        app.toast(),
        None,
        "it opened the screen and banished it too"
    );
}

#[test]
fn the_link_screen_on_gpsp_says_nothing_in_the_banner() {
    let (mut app, _d) = playing_on(Core::Gpsp);
    app.apply(Action::GameMenu);
    assert!(app.game_menu_open());
    assert_eq!(app.toast(), None);
}

#[test]
fn left_and_right_swap_host_and_join_and_the_screen_remembers() {
    let (mut app, _d) = playing_on(Core::Gpsp);
    app.apply(Action::GameMenu);
    app.apply(Action::GbaDown(Btn::Right));
    assert_eq!(app.game_menu(), Some(GameMenu::Pick(LinkRow::Join)));
    app.apply(Action::GbaDown(Btn::Left));
    assert_eq!(app.game_menu(), Some(GameMenu::Pick(LinkRow::Host)));
    app.apply(Action::GbaDown(Btn::Right));
    app.apply(Action::GbaDown(Btn::B));
    assert!(!app.game_menu_open());
    app.apply(Action::GameMenu);
    assert_eq!(
        app.game_menu(),
        Some(GameMenu::Pick(LinkRow::Join)),
        "the last role was forgotten"
    );
}

#[test]
fn b_on_pick_hands_the_game_back() {
    let (mut app, _d) = playing_on(Core::Gpsp);
    app.apply(Action::GameMenu);
    app.apply(Action::GbaDown(Btn::B));
    assert!(!app.game_menu_open());
    assert!(matches!(app.phase(), Phase::Playing { .. }));
}

#[test]
fn the_game_menu_does_not_open_on_the_shelf() {
    let d = common::tmp_root_with_carts(&["Emerald", "Zzz"]);
    let mut app = common::boot(d.path());
    app.apply(Action::GameMenu);
    assert!(!app.game_menu_open(), "the shelf raised the in-game menu");
    assert!(matches!(app.phase(), Phase::Shelf));
    app.apply(Action::QuickMenu);
    assert!(
        matches!(app.phase(), Phase::Settings { .. }),
        "the shelf lost its quick menu"
    );
}

#[test]
fn the_host_is_client_zero_and_the_joiner_client_one() {
    assert_eq!(LinkRow::Host.client_id(), 0);
    assert_eq!(LinkRow::Join.client_id(), 1);
    assert_eq!(LinkRow::Host.role(), LinkRole::Host);
    assert_eq!(LinkRow::Join.role(), LinkRole::Join);
    assert_eq!(LinkRow::from_client_id(0), LinkRow::Host);
    assert_eq!(LinkRow::from_client_id(1), LinkRow::Join);
    assert_eq!(LinkRow::Host.other(), LinkRow::Join);
}

#[test]
fn a_on_pick_starts_the_link_in_the_picked_role() {
    let (mut app, _d) = playing_on(Core::Gpsp);
    app.apply(Action::GameMenu);
    app.apply(Action::GbaDown(Btn::Right));
    app.apply(Action::GbaDown(Btn::A));
    assert!(
        matches!(
            app.game_menu(),
            Some(GameMenu::Working {
                role: LinkRow::Join,
                step: LinkStep::Radio,
                ..
            })
        ),
        "A did not start a joiner: {:?}",
        app.game_menu()
    );
    app.apply(Action::GbaDown(Btn::B));
    settle(&mut app);
}

#[test]
fn each_failure_says_which_one_it_was() {
    for (kind, want) in [
        (io::ErrorKind::TimedOut, LinkFail::NobodyCame),
        (io::ErrorKind::ConnectionRefused, LinkFail::PeerVanished),
    ] {
        let (mut app, _d) = playing_on(Core::Gpsp);
        app.apply(Action::GameMenu);
        app.start_link(fake_starter(move |_, _| Err(io_err(kind))), 0);
        settle(&mut app);
        assert!(matches!(app.game_menu(), Some(GameMenu::Failed { fail, .. }) if fail == want));
    }
    let lines: Vec<&str> = [
        LinkFail::Radio,
        LinkFail::NobodyCame,
        LinkFail::PeerVanished,
    ]
    .iter()
    .map(|f| f.line())
    .collect();
    assert_eq!(
        lines.len(),
        lines.iter().collect::<std::collections::HashSet<_>>().len(),
        "two failures share a sentence, which is a generic 'link failed' in disguise"
    );
}

#[test]
fn b_on_a_failure_puts_the_player_back_in_the_game() {
    let (mut app, _d) = playing_on(Core::Gpsp);
    app.apply(Action::GameMenu);
    app.start_link(fake_starter(|_, _| Err(io_err(io::ErrorKind::TimedOut))), 0);
    settle(&mut app);
    assert!(matches!(
        app.game_menu(),
        Some(GameMenu::Failed {
            fail: LinkFail::NobodyCame,
            ..
        })
    ));
    app.apply(Action::GbaDown(Btn::B));
    assert!(!app.game_menu_open());
    assert!(
        matches!(app.phase(), Phase::Playing { .. }),
        "a failed link ate the session"
    );
    assert!(!app.link_active(), "a failed link started a session anyway");
}

#[test]
fn a_cancelled_link_says_nothing_and_returns_to_the_game() {
    let (mut app, _d) = playing_on(Core::Gpsp);
    app.apply(Action::GameMenu);
    app.start_link(
        fake_starter(|_, cancel: &Cancel| {
            let deadline = Instant::now() + BAIL;
            while !cancel.is_cancelled() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(2));
            }
            Err(io_err(io::ErrorKind::Interrupted))
        }),
        0,
    );
    app.update(1.0 / 60.0);
    app.apply(Action::GbaDown(Btn::B));
    settle(&mut app);
    assert!(!app.game_menu_open(), "the cancel left a screen behind");
    assert!(matches!(app.phase(), Phase::Playing { .. }));
}

#[test]
fn a_link_that_comes_up_holds_linked_for_a_second_then_hands_the_game_back() {
    let (mut app, _d) = playing_on(Core::Gpsp);
    app.apply(Action::GameMenu);
    let port = common::free_port();
    let far = std::thread::spawn(move || TcpLink::host("127.0.0.1", port).expect("host"));
    std::thread::sleep(Duration::from_millis(150));
    app.start_link(
        fake_starter(move |_, _| TcpLink::join("127.0.0.1", port)),
        0,
    );
    settle(&mut app);
    let _far = far.join().expect("host thread");

    assert!(matches!(
        app.game_menu(),
        Some(GameMenu::Linked {
            role: LinkRow::Host,
            ..
        })
    ));
    assert!(
        app.link_active(),
        "the session waited for the screen instead of starting"
    );
    let (client_id, _transport) = app.take_link_transport().expect("no transport handed on");
    assert_eq!(client_id, 0);

    for press in [Btn::A, Btn::B] {
        app.apply(Action::GbaDown(press));
    }
    app.apply(Action::GameMenu);
    assert!(
        matches!(app.game_menu(), Some(GameMenu::Linked { .. })),
        "the hold took a press"
    );

    let frames = (LINKED_HOLD_MS as f32 / (1000.0 / 60.0)) as usize;
    for _ in 0..frames - 2 {
        app.update(1.0 / 60.0);
    }
    assert!(app.game_menu_open(), "LINKED left before its second");
    for _ in 0..4 {
        app.update(1.0 / 60.0);
    }
    assert!(!app.game_menu_open(), "LINKED never handed the game back");
    assert!(app.link_active());
}

#[test]
fn a_peer_lost_during_the_hold_closes_the_screen_and_breaks_the_badge() {
    let (mut app, _d) = playing_on(Core::Gpsp);
    app.apply(Action::GameMenu);
    let port = common::free_port();
    let far = std::thread::spawn(move || TcpLink::host("127.0.0.1", port).expect("host"));
    std::thread::sleep(Duration::from_millis(150));
    app.start_link(
        fake_starter(move |_, _| TcpLink::join("127.0.0.1", port)),
        1,
    );
    settle(&mut app);
    let _far = far.join().expect("host thread");
    assert!(matches!(app.game_menu(), Some(GameMenu::Linked { .. })));
    app.peer_lost();
    assert!(
        !app.game_menu_open(),
        "LINKED stayed up over a link that just died"
    );
    assert_eq!(app.link_badge(), omega_ui::LinkBadge::JoinedLost);
}

#[test]
fn b_during_the_radio_step_does_not_hand_the_game_back_early() {
    let (mut app, _d) = playing_on(Core::Gpsp);
    app.apply(Action::GameMenu);
    let (release, held) = channel::<()>();
    app.start_link(
        LinkStarter::spawn_with(
            Box::new(move |_, _| {
                held.recv().expect("released");
                Ok(())
            }),
            Box::new(|| {}),
            LinkRole::Host,
            0,
            Box::new(|_, cancel: &Cancel| {
                Err(io_err(if cancel.is_cancelled() {
                    io::ErrorKind::Interrupted
                } else {
                    io::ErrorKind::TimedOut
                }))
            }),
        ),
        0,
    );
    for _ in 0..10 {
        app.update(1.0 / 60.0);
    }
    app.apply(Action::GbaDown(Btn::B));
    for _ in 0..10 {
        app.update(1.0 / 60.0);
    }
    assert!(
        matches!(app.game_menu(), Some(GameMenu::Working { .. })),
        "B handed the game back while the radio was still coming up behind it"
    );
    release.send(()).expect("release the radio");
    settle(&mut app);
    assert!(!app.game_menu_open(), "the cancel never landed at all");
}

#[test]
fn a_shut_lid_cancels_the_link_it_interrupted() {
    let (mut app, _d) = playing_on(Core::Gpsp);
    app.apply(Action::GameMenu);
    let cancelled = Arc::new(AtomicBool::new(false));
    let seen = cancelled.clone();
    app.start_link(
        fake_starter(move |_, cancel: &Cancel| {
            let deadline = Instant::now() + BAIL;
            while !cancel.is_cancelled() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(2));
            }
            seen.store(cancel.is_cancelled(), Ordering::SeqCst);
            Err(io_err(io::ErrorKind::Interrupted))
        }),
        0,
    );
    app.update(1.0 / 60.0);
    app.apply(Action::LidClose);
    assert!(
        !app.game_menu_open(),
        "the overlay outlived the game it was drawn over"
    );
    let deadline = Instant::now() + BAIL;
    while !cancelled.load(Ordering::SeqCst) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        cancelled.load(Ordering::SeqCst),
        "a starter dropped mid-wait leaves a host's access point up for thirty seconds"
    );
}

#[test]
fn the_shortcut_opens_the_connected_screen_over_a_live_session() {
    let (mut app, _d) = playing_on(Core::Gpsp);
    let log = watched(&mut app);
    app.begin_link(0);
    app.apply(Action::GameMenu);
    assert!(
        matches!(app.game_menu(), Some(GameMenu::Linked { opened: true, .. })),
        "the shortcut did not open the connected screen"
    );
    assert!(app.link_active(), "opening the screen ended the session");
    assert_eq!(app.toast(), None, "nothing has happened to announce yet");
    assert!(
        log.jobs().is_empty(),
        "the radio was touched by a screen that only opened"
    );
}

#[test]
fn b_leaves_the_session_running() {
    let (mut app, _d) = playing_on(Core::Gpsp);
    app.begin_link(0);
    app.apply(Action::GameMenu);
    let log = watched(&mut app);
    app.apply(Action::GbaDown(Btn::B));
    assert!(!app.game_menu_open(), "B did not leave the screen");
    assert!(app.link_active(), "B ended the session it was opened over");
    assert!(
        !log.jobs().contains(&RadioJob::Cool),
        "leaving a live session cooled the radio it runs on"
    );
}

#[test]
fn a_ends_the_session_and_says_so() {
    let (mut app, _d) = playing_on(Core::Gpsp);
    app.begin_link(0);
    app.apply(Action::GameMenu);
    let log = watched(&mut app);
    app.apply(Action::GbaDown(Btn::A));
    assert!(!app.link_active(), "A left the session running");
    assert_eq!(app.toast(), Some(Toast::LinkEnded));
    assert!(
        matches!(app.game_menu(), Some(GameMenu::Unplug { .. })),
        "A did not put the plug back out: {:?}",
        app.game_menu()
    );
    for _ in 0..((UNPLUG_HOLD_MS / 16 + 4) as usize) {
        app.update(1.0 / 60.0);
    }
    assert!(!app.game_menu_open(), "the screen stayed up over the game");
    assert_eq!(log.jobs(), vec![RadioJob::Down, RadioJob::Cool]);
}

#[test]
fn a_peer_ending_the_link_unplugs_on_this_device_too() {
    let (mut app, _d) = playing_on(Core::Gpsp);
    app.begin_link(0);
    assert!(!app.game_menu_open(), "nothing should be on screen yet");

    app.peer_ended();

    assert!(
        !app.link_active(),
        "the ending waited on the animation instead of the other way round"
    );
    assert!(
        matches!(app.game_menu(), Some(GameMenu::Unplug { .. })),
        "the far end's ending did not unplug on this device: {:?}",
        app.game_menu()
    );
    assert_eq!(app.toast(), Some(Toast::PeerEnded));

    for _ in 0..((UNPLUG_HOLD_MS / 16 + 4) as usize) {
        app.update(1.0 / 60.0);
    }
    assert!(
        !app.game_menu_open(),
        "the unplug screen never left by itself"
    );
}

#[test]
fn the_link_screen_draws_its_panel_over_the_backdrop_in_place_of_the_game() {
    let (mut app, _d) = playing_on(Core::Gpsp);
    let panel = Lone {
        tex: TexId::from_raw(700),
        w: 200,
        h: 49,
    };
    app.set_link_panel(panel);
    app.apply(Action::GameMenu);
    assert_eq!(
        app.link_view(),
        Some(LinkView {
            role: LinkRow::Host,
            kind: LinkKind::Cable,
            picking: true,
            status: None,
            // a GBA game on gpSP over the cable can link online: PLAY on top, Local to begin
            online: Some(false),
            detail: None,
            rooms: None,
            fields: vec![
                (LinkField::Play, RowValue::Choice("Local")),
                (LinkField::With, RowValue::Choice("Proto-Zero")),
                (LinkField::Role, RowValue::Choice("Host")),
                (LinkField::Mode, RowValue::Choice("Cable")),
            ],
            // the cursor starts on ROLE, the row most often changed
            lit: Some(2),
        })
    );
    let mut out = Vec::new();
    app.draw(&mut out);
    let ground = out
        .iter()
        .position(|d| match *d {
            Draw::Rect { w, h, .. } | Draw::Tex { w, h, .. } => {
                w >= out_w() as f32 && h == out_h() as f32
            }
            _ => false,
        })
        .expect("the screen drew no backdrop over the game");
    let (at, x, y, w) = out
        .iter()
        .enumerate()
        .find_map(|(i, d)| match *d {
            Draw::Tex { tex, x, y, w, .. } if tex == panel.tex => Some((i, x, y, w)),
            _ => None,
        })
        .expect("the LINK panel never reached the frame");
    assert!(at > ground, "the panel is under the backdrop");
    let px = SPRITE_PX as f32;
    assert_eq!(w, 200.0 * px, "the panel is not drawn at 2x");
    assert_eq!(
        x + w / 2.0,
        out_w() as f32 / 2.0,
        "the panel is not in the middle"
    );
    assert!(
        x % px == 0.0 && y % px == 0.0,
        "the panel is off the art grid"
    );
}

fn session_playing_on_gpsp() -> (Session, TempDir, Millis) {
    let d = common::tmp_root_with_carts(&["Emerald"]);
    common::write_retail_header(&d, "Emerald", "POKEMON RUBY", "AXVE");
    omega_store::write_selected_core(d.path(), "Emerald", Core::Gpsp).expect("write core");
    write_app_state(
        d.path(),
        &AppState {
            cart: Some("Emerald".into()),
            clock_set: true,
            utc_offset_min: 0,
            ..Default::default()
        },
    )
    .expect("write omega-zero.state");
    let mut s = Session::boot(d.path().to_path_buf());
    let mut now: Millis = 0;
    let deadline = Instant::now() + Duration::from_secs(10);
    while !matches!(s.app().phase(), Phase::Playing { .. }) {
        assert!(Instant::now() < deadline, "the cart never seated");
        step(&mut s, &mut now, &[]);
        std::thread::sleep(Duration::from_millis(1));
    }
    (s, d, now)
}

fn step(s: &mut Session, now: &mut Millis, events: &[RawEvent]) {
    *now += 16;
    s.feed(events.iter().copied(), *now);
    s.update(1.0 / 60.0);
}

fn runs_at(s: &mut Session, now: &mut Millis, want: Speed) -> bool {
    let deadline = Instant::now() + BAIL;
    while s.observed_speed() != Some(want) {
        if Instant::now() >= deadline {
            return false;
        }
        step(s, now, &[]);
        std::thread::sleep(Duration::from_millis(1));
    }
    true
}

#[test]
fn the_open_menu_pauses_the_game_underneath_it() {
    let (mut s, _d, mut now) = session_playing_on_gpsp();
    assert!(
        runs_at(&mut s, &mut now, Speed::Normal),
        "the game never started running, so pausing it proves nothing"
    );
    step(
        &mut s,
        &mut now,
        &[RawEvent::Down(Btn::Select), RawEvent::Down(Btn::Menu)],
    );
    assert!(
        s.app().game_menu_open(),
        "SELECT+MENU never reached the app through the gesture layer"
    );
    assert!(
        runs_at(&mut s, &mut now, Speed::Paused),
        "the game ran on behind the menu"
    );
}

#[test]
fn a_started_link_reaches_the_emulator_thread_with_its_transport() {
    let (mut s, _d, mut now) = session_playing_on_gpsp();
    let port = common::free_port();
    let far = std::thread::spawn(move || TcpLink::host("127.0.0.1", port).expect("host"));
    std::thread::sleep(Duration::from_millis(150));
    s.app_mut().start_link(
        fake_starter(move |_, _| TcpLink::join("127.0.0.1", port)),
        1,
    );
    let deadline = Instant::now() + BAIL;
    while s.app().game_menu_open() {
        assert!(Instant::now() < deadline, "the link never came up");
        step(&mut s, &mut now, &[]);
        std::thread::sleep(Duration::from_millis(1));
    }
    let _far = far.join().expect("host thread");
    assert!(s.app().link_active(), "no session started at all");
    assert_eq!(s.app().link_client_id(), Some(1), "the joiner is client 1");
    let deadline = Instant::now() + BAIL;
    while !s.emu().is_some_and(|e| e.net().is_active()) {
        assert!(
            Instant::now() < deadline,
            "the transport never reached the emulator thread"
        );
        step(&mut s, &mut now, &[]);
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn a_button_the_menu_is_using_never_reaches_the_game() {
    let (mut s, _d, mut now) = session_playing_on_gpsp();
    step(
        &mut s,
        &mut now,
        &[RawEvent::Down(Btn::Select), RawEvent::Down(Btn::Menu)],
    );
    assert!(s.app().game_menu_open(), "the chord never reached the app");
    step(&mut s, &mut now, &[RawEvent::Down(Btn::A)]);
    assert_eq!(
        s.emu().expect("a core is running").input(),
        ButtonMask(0),
        "the press that picked a row was handed to the game as well"
    );
}

#[test]
fn a_dropped_peer_breaks_the_badge_and_ends_the_session_end_to_end() {
    let (mut s, _d, mut now) = session_playing_on_gpsp();
    let port = common::free_port();
    let far = std::thread::spawn(move || TcpLink::host("127.0.0.1", port).expect("host"));
    std::thread::sleep(Duration::from_millis(150));
    s.app_mut().start_link(
        fake_starter(move |_, _| TcpLink::join("127.0.0.1", port)),
        1,
    );
    let deadline = Instant::now() + BAIL;
    while s.app().game_menu_open() {
        assert!(Instant::now() < deadline, "the link never came up");
        step(&mut s, &mut now, &[]);
        std::thread::sleep(Duration::from_millis(1));
    }
    let far = far.join().expect("host thread");

    let deadline = Instant::now() + BAIL;
    while !(s.app().link_active() && s.emu().is_some_and(|e| e.net().is_active())) {
        assert!(
            Instant::now() < deadline,
            "the link never went live on both sides"
        );
        step(&mut s, &mut now, &[]);
        std::thread::sleep(Duration::from_millis(2));
    }

    drop(far);

    let deadline = Instant::now() + BAIL;
    while s.app().link_badge() != omega_ui::LinkBadge::JoinedLost {
        assert!(Instant::now() < deadline, "the badge never broke");
        step(&mut s, &mut now, &[]);
        std::thread::sleep(Duration::from_millis(2));
    }

    let margin_steps = (LINK_LOST_MS / 16) as usize + 30;
    for _ in 0..margin_steps {
        step(&mut s, &mut now, &[]);
    }
    assert!(!s.app().link_active(), "the session never ended");

    let deadline = Instant::now() + BAIL;
    while s.emu().is_some_and(|e| e.net().is_active()) {
        assert!(
            Instant::now() < deadline,
            "bridge_link never carried the ending to the emulator thread"
        );
        step(&mut s, &mut now, &[]);
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn a_peer_that_ends_the_link_ends_this_session_without_waiting_out_the_timeout() {
    let (mut s, _d, mut now) = session_playing_on_gpsp();
    let port = common::free_port();
    let far = std::thread::spawn(move || TcpLink::host("127.0.0.1", port).expect("host"));
    std::thread::sleep(Duration::from_millis(150));
    s.app_mut().start_link(
        fake_starter(move |_, _| TcpLink::join("127.0.0.1", port)),
        1,
    );
    let deadline = Instant::now() + BAIL;
    while s.app().game_menu_open() {
        assert!(Instant::now() < deadline, "the link never came up");
        step(&mut s, &mut now, &[]);
        std::thread::sleep(Duration::from_millis(1));
    }
    let mut far = far.join().expect("host thread");

    let deadline = Instant::now() + BAIL;
    while !(s.app().link_active() && s.emu().is_some_and(|e| e.net().is_active())) {
        assert!(
            Instant::now() < deadline,
            "the link never went live on both sides"
        );
        step(&mut s, &mut now, &[]);
        std::thread::sleep(Duration::from_millis(2));
    }

    far.send_end();
    assert!(
        !far.is_closed(),
        "the far socket was already closed, so nothing below is about the message"
    );

    let began = now;
    let deadline = Instant::now() + BAIL;
    while s.app().link_active() {
        assert!(
            Instant::now() < deadline,
            "the far end's ending never reached this session"
        );
        step(&mut s, &mut now, &[]);
        std::thread::sleep(Duration::from_millis(2));
    }

    assert!(
        now - began < LINK_LOST_MS,
        "the session took {}ms to end, which is the lost-peer timeout rather than the message",
        now - began
    );
    assert_eq!(
        s.app().toast(),
        Some(Toast::PeerEnded),
        "the banner did not say the link had been ended from the other end"
    );
    assert_eq!(
        s.app().link_badge(),
        omega_ui::LinkBadge::Off,
        "a deliberate ending broke the badge as if the peer had vanished"
    );

    let deadline = Instant::now() + BAIL;
    while s.emu().is_some_and(|e| e.net().is_active()) {
        assert!(
            Instant::now() < deadline,
            "bridge_link never carried the ending to the emulator thread"
        );
        step(&mut s, &mut now, &[]);
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn fake_link_sprites() -> omega_zero::link_screen::LinkSprites {
    let s = |n: usize| omega_zero::link_screen::Sprite {
        tex: TexId::from_raw(n),
        w: 10,
        h: 10,
    };
    omega_zero::link_screen::LinkSprites {
        port: s(1),
        plug_host: s(2),
        plug_join: s(3),
        adapter: s(4),
        cable: s(5),
        arcs_right: [s(7), s(8), s(9)],
        arcs_left: [s(10), s(11), s(12)],
        clicks: s(13),
        switch: s(14),
    }
}

fn seated_on_gpsp(d: &TempDir) -> App {
    seated_on(d, Core::Gpsp)
}

fn seated_on(d: &TempDir, core: Core) -> App {
    seated_on_platform(d, core, Platform::Gba)
}

fn seated_on_platform(d: &TempDir, core: Core, platform: Platform) -> App {
    common::hold_link_port();
    let mut app = common::boot(d.path());
    app.apply(Action::Insert);
    app.set_core(core);
    app.set_platform(platform);
    app.on_core_ready();
    for _ in 0..120 {
        app.update(1.0 / 60.0);
    }
    app.set_link_sprites(fake_link_sprites());
    app
}

fn open_link_screen(d: &TempDir) -> Vec<Draw> {
    let mut app = seated_on_gpsp(d);
    app.apply(Action::GameMenu);
    let mut out = Vec::new();
    app.draw(&mut out);
    out
}

#[test]
fn a_pokemon_cart_shows_the_adapter() {
    let d = common::tmp_root_with_carts(&["Zzz"]);
    common::write_retail_header(&d, "Pokemon Emerald", "POKEMON EMER", "BPEE");
    let out = open_link_screen(&d);
    assert!(
        out.iter()
            .any(|d| matches!(*d, Draw::Tex { tex, .. } if tex == TexId::from_raw(4))),
        "no adapter"
    );
    assert!(
        !out.iter()
            .any(|d| matches!(*d, Draw::Tex { tex, .. } if tex == TexId::from_raw(2))),
        "a plug on a wireless cart"
    );
}

#[test]
fn a_pokemon_hack_shows_the_cable() {
    let d = common::tmp_root_with_carts(&["Zzz"]);
    common::write_retail_header(&d, "Pokemon Emerald", "POKEMON EMER", "BPEE");
    let rom = d.path().join("Games/GBA").join("Pokemon Emerald.gba");
    let mut bytes = std::fs::read(&rom).expect("read rom");
    bytes[3] = 0;
    std::fs::write(&rom, bytes).expect("rewrite rom");
    let out = open_link_screen(&d);
    assert!(
        out.iter()
            .any(|d| matches!(*d, Draw::Tex { tex, .. } if tex == TexId::from_raw(2))),
        "no plug"
    );
    assert!(
        !out.iter()
            .any(|d| matches!(*d, Draw::Tex { tex, .. } if tex == TexId::from_raw(4))),
        "the adapter on a Pokémon hack"
    );
}

fn select(app: &mut App) {
    app.apply(Action::GbaDown(Btn::Select));
    app.apply(Action::GbaUp(Btn::Select));
}

fn drawn_hardware(app: &App) -> LinkKind {
    let mut out = Vec::new();
    app.draw(&mut out);
    let drew = |n: usize| {
        out.iter().any(|d| {
            matches!(*d, Draw::Tex { tex, .. } | Draw::Turned { tex, .. }
                if tex == TexId::from_raw(n))
        })
    };
    match (drew(2) || drew(3), drew(4)) {
        (true, false) => LinkKind::Cable,
        (false, true) => LinkKind::Wireless,
        other => panic!("the screen drew (plug, adapter) = {other:?}"),
    }
}

/// Whether the screen drew the adapter, and whether it drew the Switch.
fn drawn_texes(app: &App) -> (bool, bool) {
    let mut out = Vec::new();
    app.draw(&mut out);
    let drew = |n: usize| {
        out.iter().any(|d| {
            matches!(*d, Draw::Tex { tex, .. } | Draw::Turned { tex, .. }
                if tex == TexId::from_raw(n))
        })
    };
    (drew(4), drew(14))
}

fn reaches_waiting(app: &mut App) -> bool {
    let deadline = Instant::now() + BAIL;
    while !matches!(
        app.game_menu(),
        Some(GameMenu::Working {
            step: LinkStep::Waiting,
            ..
        })
    ) {
        if Instant::now() >= deadline {
            return false;
        }
        app.update(1.0 / 60.0);
        std::thread::sleep(Duration::from_millis(1));
    }
    true
}

fn idle(app: &mut App, ms: u64) {
    let until = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < until {
        app.update(1.0 / 60.0);
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn switched_and_picked() -> (App, TempDir) {
    let (mut app, d) = playing_on(Core::Gpsp);
    app.apply(Action::GameMenu);
    app.apply(Action::GbaDown(Btn::Right));
    select(&mut app);
    app.apply(Action::GbaDown(Btn::A));
    (app, d)
}

#[test]
fn select_on_pick_switches_the_hardware_and_the_cart_keeps_it() {
    let (mut app, _d) = playing_on(Core::Gpsp);
    app.set_link_sprites(fake_link_sprites());
    app.apply(Action::GameMenu);
    assert_eq!(
        drawn_hardware(&app),
        LinkKind::Cable,
        "the test cart's own header links by cable"
    );
    select(&mut app);
    assert_eq!(
        drawn_hardware(&app),
        LinkKind::Wireless,
        "SELECT switched nothing"
    );
    assert_eq!(
        app.game_menu(),
        Some(GameMenu::Pick(LinkRow::Host)),
        "SELECT did more than switch the hardware"
    );
    app.apply(Action::GbaDown(Btn::B));
    app.apply(Action::GameMenu);
    assert_eq!(
        drawn_hardware(&app),
        LinkKind::Wireless,
        "the switch was forgotten when the screen closed"
    );
    select(&mut app);
    assert_eq!(
        drawn_hardware(&app),
        LinkKind::Cable,
        "SELECT only goes one way"
    );
}

#[test]
fn a_in_the_mode_the_game_already_runs_starts_the_link_straight_away() {
    let _link = common::link_port_lock();
    let (mut app, _d) = playing_on(Core::Gpsp);
    app.apply(Action::GameMenu);
    app.apply(Action::GbaDown(Btn::Right));
    select(&mut app);
    select(&mut app);
    app.apply(Action::GbaDown(Btn::A));
    assert_eq!(
        app.take_link_reload(),
        None,
        "a mode the game already runs asked for a reload"
    );
    assert!(reaches_waiting(&mut app), "A started no link");
    app.apply(Action::GbaDown(Btn::B));
    settle(&mut app);
}

#[test]
fn a_in_a_switched_mode_asks_for_the_game_to_reload_first() {
    let _link = common::link_port_lock();
    let (mut app, _d) = switched_and_picked();
    assert_eq!(
        app.take_link_reload(),
        Some(("Emerald".to_string(), "rfu")),
        "no reload asked for, or the wrong one"
    );
    assert_eq!(
        app.take_link_reload(),
        None,
        "the request was handed on twice"
    );
    assert!(
        matches!(
            app.game_menu(),
            Some(GameMenu::Working {
                role: LinkRow::Join,
                step: LinkStep::Radio,
                ..
            })
        ),
        "the screen did not go to its first step: {:?}",
        app.game_menu()
    );
    idle(&mut app, 150);
    assert!(
        matches!(
            app.game_menu(),
            Some(GameMenu::Working {
                step: LinkStep::Radio,
                ..
            })
        ),
        "a link started before the game reloaded: {:?}",
        app.game_menu()
    );
}

#[test]
fn the_reload_finishing_starts_the_link() {
    let _link = common::link_port_lock();
    let (mut app, _d) = switched_and_picked();
    let Some(GameMenu::Working { since, .. }) = app.game_menu() else {
        panic!("A did not start working: {:?}", app.game_menu());
    };
    app.take_link_reload().expect("no reload asked for");
    idle(&mut app, 50);
    app.link_reload_done();
    assert!(
        matches!(
            app.game_menu(),
            Some(GameMenu::Working { role: LinkRow::Join, since: s, .. }) if s == since
        ),
        "the screen started over: {:?}",
        app.game_menu()
    );
    assert!(
        reaches_waiting(&mut app),
        "the reload finished and no link started"
    );
    app.apply(Action::GbaDown(Btn::B));
    settle(&mut app);
}

#[test]
fn b_during_the_reload_hands_the_game_back_once_it_finishes() {
    let _link = common::link_port_lock();
    let (mut app, _d) = switched_and_picked();
    app.take_link_reload().expect("no reload asked for");
    app.apply(Action::GbaDown(Btn::B));
    idle(&mut app, 50);
    assert!(
        matches!(app.game_menu(), Some(GameMenu::Working { .. })),
        "B handed the game back while it was still loading"
    );
    app.link_reload_done();
    assert!(!app.game_menu_open(), "the cancel left a screen behind");
    assert!(matches!(app.phase(), Phase::Playing { .. }));
    idle(&mut app, 150);
    assert!(!app.game_menu_open(), "a link started anyway");
    assert!(!app.link_active());
}

#[test]
fn a_reload_that_fails_goes_back_to_the_mode_the_game_came_from() {
    let _link = common::link_port_lock();
    let (mut app, _d) = switched_and_picked();
    app.set_link_sprites(fake_link_sprites());
    assert_eq!(app.take_link_reload(), Some(("Emerald".to_string(), "rfu")));
    app.link_reload_failed();
    assert_eq!(
        app.take_link_reload(),
        Some(("Emerald".to_string(), "auto")),
        "the reload that failed did not go back to the mode the game came from"
    );
    assert!(
        matches!(app.game_menu(), Some(GameMenu::Working { .. })),
        "the screen closed with the game still loading behind it"
    );
    app.link_reload_done();
    assert!(
        !app.game_menu_open(),
        "the screen stayed up over a switch that never happened"
    );
    assert!(matches!(app.phase(), Phase::Playing { .. }));
    assert!(
        app.refusal_active(app.now()),
        "the game came back without saying the switch was refused"
    );
    idle(&mut app, 150);
    assert!(!app.game_menu_open(), "a link started anyway");
    assert!(!app.link_active());
    app.apply(Action::GameMenu);
    assert_eq!(
        drawn_hardware(&app),
        LinkKind::Cable,
        "the cart kept the switch that failed"
    );
}

#[test]
fn a_game_that_loads_in_neither_mode_comes_back_out_refused() {
    let _link = common::link_port_lock();
    let (mut app, _d) = switched_and_picked();
    app.take_link_reload().expect("no reload asked for");
    app.link_reload_failed();
    app.take_link_reload().expect("no way back asked for");
    app.link_reload_failed();
    assert_eq!(app.take_link_reload(), None, "a third load was asked for");
    assert!(!app.game_menu_open(), "the screen outlived the game");
    assert!(
        matches!(app.phase(), Phase::Ejecting { .. }),
        "the cart stayed seated with no game: {:?}",
        app.phase()
    );
    assert!(
        app.alert_visible(),
        "the cart came out without saying it was refused"
    );
    for _ in 0..120 {
        app.update(1.0 / 60.0);
    }
    assert!(matches!(app.phase(), Phase::Shelf), "{:?}", app.phase());
}

#[test]
fn a_lid_shut_over_a_game_that_loads_in_neither_mode_opens_onto_the_shelf() {
    let _link = common::link_port_lock();
    let (mut app, _d) = switched_and_picked();
    app.take_link_reload().expect("no reload asked for");
    app.apply(Action::LidClose);
    assert!(matches!(app.phase(), Phase::Doze { .. }));
    app.link_reload_failed();
    assert_eq!(
        app.take_link_reload(),
        Some(("Emerald".to_string(), "auto")),
        "the shut lid dropped the way back"
    );
    app.link_reload_failed();
    app.apply(Action::LidOpen);
    assert!(
        matches!(app.phase(), Phase::Shelf),
        "the lid opened onto a cart with no game: {:?}",
        app.phase()
    );
}

#[test]
fn select_is_refused_where_gpsp_would_link_the_same_either_way() {
    let _link = common::link_port_lock();
    let d = common::tmp_root_with_carts(&["Zzz"]);
    common::write_retail_header(&d, "Mario Golf", "MARIO GOLF", "BMGE");
    let mut app = seated_on_gpsp(&d);
    app.apply(Action::GameMenu);
    assert_eq!(drawn_hardware(&app), LinkKind::Wireless);
    app.apply(Action::GbaDown(Btn::Right));
    select(&mut app);
    assert!(app.refusal_active(app.now()), "SELECT was not refused");
    assert_eq!(
        drawn_hardware(&app),
        LinkKind::Wireless,
        "a plug drawn over a game gpSP links by adapter"
    );
    assert_eq!(app.game_menu(), Some(GameMenu::Pick(LinkRow::Join)));
    app.apply(Action::GbaDown(Btn::A));
    assert_eq!(
        app.take_link_reload(),
        None,
        "a reload for a mode gpSP would not change"
    );
    assert!(reaches_waiting(&mut app), "A started no link");
    app.apply(Action::GbaDown(Btn::B));
    settle(&mut app);
}

#[test]
fn a_reloads_only_for_a_serial_the_core_was_not_loaded_with() {
    let _link = common::link_port_lock();
    let (mut app, _d) = playing_on(Core::Gpsp);
    app.set_link_loaded("rfu");
    app.apply(Action::GameMenu);
    app.apply(Action::GbaDown(Btn::Right));
    select(&mut app);
    app.apply(Action::GbaDown(Btn::A));
    assert_eq!(
        app.take_link_reload(),
        None,
        "the adapter, picked over a core loaded on rfu, asked for a reload"
    );
    assert!(reaches_waiting(&mut app), "A started no link");
    app.apply(Action::GbaDown(Btn::B));
    settle(&mut app);
    let after_cancel = app.game_menu();
    app.apply(Action::GameMenu);
    select(&mut app);
    let picking = app.game_menu();
    app.apply(Action::GbaDown(Btn::A));
    assert_eq!(
        app.take_link_reload(),
        Some(("Emerald".to_string(), "auto")),
        "the cable, picked over a core loaded on rfu, linked without a reload \
         (after the cancel: {after_cancel:?}, picking: {picking:?})"
    );
}

struct RefusedResume;

impl Snapshot for RefusedResume {
    fn state(&self) -> Option<Vec<u8>> {
        Some(vec![0; 8])
    }

    fn save_ram(&self) -> Option<Vec<u8>> {
        None
    }

    fn thumb(&self) -> Option<Vec<u8>> {
        None
    }

    fn load(&self, _state: Vec<u8>) {}

    fn resume_trusted(&self) -> bool {
        false
    }
}

#[test]
fn a_switch_is_refused_over_a_resume_the_core_would_not_take() {
    let _link = common::link_port_lock();
    let (mut app, _d) = playing_on(Core::Gpsp);
    app.set_snapshot(Box::new(RefusedResume));
    app.apply(Action::GameMenu);
    app.apply(Action::GbaDown(Btn::Right));
    select(&mut app);
    app.apply(Action::GbaDown(Btn::A));
    assert_eq!(
        app.take_link_reload(),
        None,
        "a reload over a state that cannot be saved"
    );
    assert!(app.refusal_active(app.now()), "A was not refused");
    assert_eq!(
        app.game_menu(),
        Some(GameMenu::Pick(LinkRow::Join)),
        "the refusal left Pick"
    );
    select(&mut app);
    app.apply(Action::GbaDown(Btn::A));
    assert!(
        reaches_waiting(&mut app),
        "the mode the game already runs did not link"
    );
    app.apply(Action::GbaDown(Btn::B));
    settle(&mut app);
}

#[test]
fn pick_offers_return_and_link_with_mode_and_swap_between_them() {
    let (mut app, _d) = playing_on(Core::Gpsp);
    app.apply(Action::GameMenu);
    assert_eq!(app.link_bar_shown(), Some((LinkActions::Pick, 0)));
    assert_eq!(LinkActions::Pick.action(Side::Left), ("RETURN", "B"));
    assert_eq!(LinkActions::Pick.action(Side::Right), ("LINK", "A"));
    // the rows change as a settings list's do
    assert_eq!(app.link_hints(), vec![CHANGE]);
}

#[test]
fn each_link_screen_has_the_actions_todays_legend_had() {
    let actions = |a: LinkActions| (a.action(Side::Left), a.action(Side::Right));
    assert_eq!(actions(LinkActions::Working), (("CANCEL", "B"), ("", "")));
    assert_eq!(
        actions(LinkActions::Linked),
        (("RETURN", "B"), ("END LINK", "A"))
    );
    assert_eq!(actions(LinkActions::Failed), (("", ""), ("OK", "A")));
    assert_eq!(actions(LinkActions::Idle), (("", ""), ("", "")));
    let of = |m| LinkActions::of(m);
    assert_eq!(
        of(GameMenu::Linked {
            role: LinkRow::Host,
            worked: 0,
            since: 0,
            opened: true
        }),
        LinkActions::Linked
    );
    assert_eq!(
        of(GameMenu::Linked {
            role: LinkRow::Host,
            worked: 0,
            since: 0,
            opened: false
        }),
        LinkActions::Idle
    );
}

#[test]
fn linking_sinks_picks_actions_and_raises_its_own() {
    let menu = |since| GameMenu::Working {
        role: LinkRow::Host,
        step: LinkStep::Waiting,
        since,
    };
    let at = |t| omega_zero::link_screen::link_bar_place(menu(1000), t);
    assert_eq!(
        at(1000),
        (LinkActions::Pick, 0),
        "the swap did not start at rest"
    );
    let (shown, sink) = at(1080);
    assert!(
        shown == LinkActions::Pick && sink > 0,
        "pick's actions did not sink: {shown:?} {sink}"
    );
    assert_eq!(at(1000 + 280), (LinkActions::Working, 0));
}

fn counter(s: &Session) -> u64 {
    let state = s
        .emu()
        .expect("a core is running")
        .request_state()
        .recv_timeout(BAIL)
        .expect("the core gave up no state");
    u64::from_le_bytes(state.try_into().expect("mock state is 8 bytes"))
}

#[test]
fn a_link_in_a_switched_mode_reloads_the_game_and_then_starts_the_link() {
    let (mut s, _d, mut now) = session_playing_on_gpsp();
    assert!(
        runs_at(&mut s, &mut now, Speed::Normal),
        "the game never started running, so a fresh core would look the same"
    );
    step(
        &mut s,
        &mut now,
        &[RawEvent::Down(Btn::Select), RawEvent::Down(Btn::Menu)],
    );
    step(
        &mut s,
        &mut now,
        &[RawEvent::Up(Btn::Menu), RawEvent::Up(Btn::Select)],
    );
    assert!(s.app().game_menu_open(), "the chord never reached the app");
    assert!(
        runs_at(&mut s, &mut now, Speed::Paused),
        "the game ran on behind the menu"
    );
    step(&mut s, &mut now, &[RawEvent::Down(Btn::Right)]);
    step(&mut s, &mut now, &[RawEvent::Up(Btn::Right)]);
    step(&mut s, &mut now, &[RawEvent::Down(Btn::Select)]);
    step(&mut s, &mut now, &[RawEvent::Up(Btn::Select)]);

    let played = counter(&s);
    assert!(
        played > 0 && s.frames_published() > 0,
        "nothing ran before the reload"
    );

    step(&mut s, &mut now, &[RawEvent::Down(Btn::A)]);
    assert_eq!(
        s.frames_published(),
        0,
        "the emulator that was running is still the one in the slot"
    );
    let deadline = Instant::now() + BAIL;
    while s.emu().map(EmuHandle::state) != Some(CoreState::Ready) {
        assert!(Instant::now() < deadline, "the reloaded game never loaded");
        step(&mut s, &mut now, &[]);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(
        counter(&s),
        played,
        "the reloaded game did not come back where it left off"
    );

    let deadline = Instant::now() + BAIL;
    while !matches!(
        s.app().game_menu(),
        Some(GameMenu::Working {
            step: LinkStep::Waiting,
            ..
        })
    ) {
        assert!(
            Instant::now() < deadline,
            "the game reloaded and no link started: {:?}",
            s.app().game_menu()
        );
        step(&mut s, &mut now, &[]);
        std::thread::sleep(Duration::from_millis(1));
    }

    step(&mut s, &mut now, &[RawEvent::Down(Btn::B)]);
    let deadline = Instant::now() + BAIL;
    while s.app().game_menu_open() {
        assert!(Instant::now() < deadline, "the cancel never landed");
        step(&mut s, &mut now, &[]);
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn session_on_a_real_core() -> Option<(Session, TempDir, Millis)> {
    let core = common::vendored_core()?;
    let d = common::tmp_root_with_real_carts(&["Emerald"]);
    common::write_real_cart_as(&d, "Emerald", "POKEMON RUBY", "AXVE");
    omega_store::write_selected_core(d.path(), "Emerald", Core::Gpsp).expect("write core");
    std::fs::copy(
        &core,
        d.path()
            .join("System")
            .join(omega_zero::core::dylib_name(Core::Gpsp)),
    )
    .expect("plant a core under gpSP's name");
    write_app_state(
        d.path(),
        &AppState {
            cart: Some("Emerald".into()),
            clock_set: true,
            utc_offset_min: 0,
            ..Default::default()
        },
    )
    .expect("write omega-zero.state");
    let mut s = Session::boot(d.path().to_path_buf());
    let mut now: Millis = 0;
    let deadline = Instant::now() + Duration::from_secs(10);
    while !matches!(s.app().phase(), Phase::Playing { .. }) {
        assert!(Instant::now() < deadline, "the cart never seated");
        step(&mut s, &mut now, &[]);
        std::thread::sleep(Duration::from_millis(1));
    }
    Some((s, d, now))
}

#[test]
fn a_game_that_will_not_load_again_comes_back_out_of_the_slot() {
    let _g = common::core_lock();
    let Some((mut s, d, mut now)) = session_on_a_real_core() else {
        eprintln!("no host-openable dylib on this machine, skipping");
        return;
    };
    step(
        &mut s,
        &mut now,
        &[RawEvent::Down(Btn::Select), RawEvent::Down(Btn::Menu)],
    );
    step(
        &mut s,
        &mut now,
        &[RawEvent::Up(Btn::Menu), RawEvent::Up(Btn::Select)],
    );
    assert!(s.app().game_menu_open(), "the chord never reached the app");
    step(&mut s, &mut now, &[RawEvent::Down(Btn::Right)]);
    step(&mut s, &mut now, &[RawEvent::Up(Btn::Right)]);
    step(&mut s, &mut now, &[RawEvent::Down(Btn::Select)]);
    step(&mut s, &mut now, &[RawEvent::Up(Btn::Select)]);
    std::fs::remove_file(d.path().join("Games/GBA").join("Emerald.gba"))
        .expect("take the rom away");

    step(&mut s, &mut now, &[RawEvent::Down(Btn::A)]);
    let deadline = Instant::now() + BAIL;
    while !matches!(s.app().phase(), Phase::Ejecting { .. }) {
        assert!(
            Instant::now() < deadline,
            "the cart never came back out: {:?}",
            s.app().phase()
        );
        assert!(
            s.has_core() || s.app().game_menu_open(),
            "a seated cart was left playing with no core behind it"
        );
        step(&mut s, &mut now, &[]);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(
        s.app().alert_visible(),
        "the cart came out without the alert"
    );
    assert!(
        persist::read_resume(d.path(), Platform::Gba, Core::Gpsp, "Emerald").is_some(),
        "the state flushed before the reload is gone"
    );
    let deadline = Instant::now() + BAIL;
    while !matches!(s.app().phase(), Phase::Shelf) {
        assert!(
            Instant::now() < deadline,
            "the refused cart never reached the shelf"
        );
        step(&mut s, &mut now, &[]);
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn a_cart_gpsp_cannot_carry_is_refused_the_link_screen_and_told_why() {
    let d = common::tmp_root_with_carts(&["Apotris", "Zzz"]);
    common::write_retail_header(&d, "Apotris", "APOTRIS", "2ATE");
    let mut app = seated_on_gpsp(&d);
    app.apply(Action::GameMenu);
    assert!(
        !app.game_menu_open(),
        "a cart gpSP has no protocol for was offered a link screen"
    );
    assert_eq!(
        app.toast(),
        Some(omega_ui::Toast::NoLink),
        "the press did nothing and said nothing"
    );
    assert!(
        matches!(app.phase(), Phase::Playing { .. }),
        "the refusal took the game away: {:?}",
        app.phase()
    );
    assert!(
        !app.link_active(),
        "a session started for a cart gpSP will not link"
    );
}

#[test]
fn a_cart_gpsp_carries_still_opens_the_link_screen() {
    for (stem, title, code) in [
        ("Mario Golf", "MARIO GOLF", "BMGE"),
        ("Emerald", "POKEMON EMER", "BPEE"),
        ("Advance Wars", "ADVANCEWARS", "AWRE"),
    ] {
        let d = common::tmp_root_with_carts(&["Zzz"]);
        common::write_retail_header(&d, stem, title, code);
        let mut app = seated_on_gpsp(&d);
        app.apply(Action::GameMenu);
        assert!(app.game_menu_open(), "{code} was refused its link screen");
        assert_eq!(
            app.toast(),
            None,
            "{code} opened the screen and said so too"
        );
    }
}

#[test]
fn a_cart_gpsp_cannot_link_is_refused_on_gpsp_and_carried_by_mgbas_cable() {
    let refused = |core, open: bool| {
        let d = common::tmp_root_with_carts(&["Apotris", "Zzz"]);
        common::write_retail_header(&d, "Apotris", "APOTRIS", "2ATE");
        let mut app = seated_on(&d, core);
        app.apply(Action::GameMenu);
        assert_eq!(
            app.game_menu_open(),
            open,
            "{core:?} answered Apotris with the wrong screen"
        );
        app.toast()
    };
    assert_eq!(refused(Core::Gpsp, false), Some(Toast::NoLink));
    assert_eq!(refused(Core::Mgba, true), None);
}

#[test]
fn a_wireless_adapter_cart_on_mgba_still_says_to_switch_to_gpsp() {
    let d = common::tmp_root_with_carts(&["Emerald", "Zzz"]);
    common::write_retail_header(&d, "Emerald", "POKEMON EMER", "BPEE");
    let mut app = seated_on(&d, Core::Mgba);
    app.apply(Action::GameMenu);
    assert!(
        !app.game_menu_open(),
        "mGBA offered a cable to a cart that talks to the Wireless Adapter"
    );
    assert_eq!(
        app.toast(),
        Some(Toast::NeedsGpsp),
        "a cart gpSP can carry was told there is no link support for it"
    );
}

#[test]
fn a_game_boy_cart_links_on_mgba_and_is_refused_on_gpsp() {
    for (core, open) in [(Core::Mgba, true), (Core::Gpsp, false)] {
        let d = common::tmp_root_with_gb_carts(&["Pokemon Red", "Zzz"]);
        let mut app = seated_on_platform(&d, core, Platform::Gb);
        app.apply(Action::GameMenu);
        assert_eq!(
            app.game_menu_open(),
            open,
            "{core:?} answered a Game Boy cart with the wrong screen"
        );
        assert_ne!(
            app.toast(),
            Some(Toast::NeedsGpsp),
            "{core:?} told a Game Boy cart to switch to gpSP, which cannot run it at all"
        );
        if open {
            continue;
        }
        assert_eq!(
            app.toast(),
            Some(Toast::NoLink),
            "{core:?} answered a Game Boy cart with the wrong banner"
        );
        assert!(
            matches!(app.phase(), Phase::Playing { .. }),
            "{core:?}: the refusal took the game away: {:?}",
            app.phase()
        );
        assert!(
            !app.link_active(),
            "{core:?} started a link session for a Game Boy cart"
        );
    }
}

#[test]
fn the_pick_bar_names_mode_only_where_the_hardware_can_be_switched() {
    let (mut app, _d) = playing_on(Core::Gpsp);
    app.apply(Action::GameMenu);
    let mode = |app: &App| {
        let view = app.link_view().unwrap();
        view.fields
            .into_iter()
            .find(|(f, _)| *f == LinkField::Mode)
            .map(|(_, v)| v)
    };
    assert_eq!(
        mode(&app),
        Some(RowValue::Choice("Cable")),
        "a cart whose hardware can be switched did not offer to change MODE"
    );

    let d = common::tmp_root_with_carts(&["Zzz"]);
    common::write_retail_header(&d, "Mario Golf", "MARIO GOLF", "BMGE");
    let mut app = seated_on_gpsp(&d);
    app.apply(Action::GameMenu);
    assert_eq!(
        mode(&app),
        Some(RowValue::Said("Wireless")),
        "the screen offered MODE over a game gpSP links the same either way"
    );
    app.apply(Action::GbaDown(Btn::Down));
    assert_eq!(
        app.link_view().unwrap().lit,
        Some(0),
        "the cursor stopped on a MODE that cannot change"
    );
    assert_eq!(app.link_bar_shown(), Some((LinkActions::Pick, 0)));
}

#[derive(Clone, Default)]
struct RadioLog(Arc<std::sync::Mutex<Vec<RadioJob>>>);

impl RadioLog {
    fn jobs(&self) -> Vec<RadioJob> {
        self.0.lock().expect("radio log").clone()
    }
}

impl RadioJobs for RadioLog {
    fn ask(&mut self, job: RadioJob) {
        self.0.lock().expect("radio log").push(job);
    }

    fn warmed(&self) -> bool {
        false
    }
}

fn watched(app: &mut App) -> RadioLog {
    let log = RadioLog::default();
    app.set_radio_jobs(Box::new(log.clone()));
    log
}

#[test]
fn opening_the_link_screen_warms_the_radio() {
    let (mut app, _d) = playing_on(Core::Gpsp);
    let log = watched(&mut app);
    app.apply(Action::GameMenu);
    assert_eq!(log.jobs(), vec![RadioJob::Warm]);
}

#[test]
fn leaving_the_link_screen_without_a_session_cools_it() {
    let (mut app, _d) = playing_on(Core::Gpsp);
    let log = watched(&mut app);
    app.apply(Action::GameMenu);
    app.apply(Action::GbaDown(Btn::B));
    assert_eq!(log.jobs(), vec![RadioJob::Warm, RadioJob::Cool]);
}

#[test]
fn a_screen_that_closes_over_a_live_session_leaves_the_radio_alone() {
    let (mut app, _d) = playing_on(Core::Gpsp);
    app.apply(Action::GameMenu);
    let log = watched(&mut app);
    app.begin_link(0);
    app.apply(Action::GbaDown(Btn::B));
    assert!(
        !log.jobs().contains(&RadioJob::Cool),
        "cooled the radio a live session was running over"
    );
}

#[test]
fn the_shortcut_still_opens_the_screen_when_nothing_is_linked() {
    let (mut app, _d) = playing_on(Core::Gpsp);
    app.apply(Action::GameMenu);
    assert!(app.game_menu_open());
    assert_eq!(app.toast(), None);
}

/// Y on the link screen takes a GBA game on gpSP online and back; a game on mGBA has no VIA
/// row, and Y is refused.
#[test]
fn y_takes_a_gpsp_game_online_and_mgba_has_no_via() {
    let (mut app, _d) = playing_on(Core::Gpsp);
    app.apply(Action::GameMenu);
    assert_eq!(app.link_view().unwrap().online, Some(false));
    app.apply(Action::GbaDown(Btn::Y));
    assert_eq!(
        app.link_view().unwrap().online,
        Some(true),
        "Y did not go online"
    );
    app.apply(Action::GbaDown(Btn::Y));
    assert_eq!(
        app.link_view().unwrap().online,
        Some(false),
        "Y did not come back nearby"
    );

    let (mut app, _d) = playing_on(Core::Mgba);
    app.apply(Action::GameMenu);
    assert_eq!(
        app.link_view().unwrap().online,
        None,
        "mGBA was offered online play"
    );
    assert!(
        app.link_view()
            .unwrap()
            .fields
            .iter()
            .all(|(f, _)| *f != LinkField::Play),
        "mGBA has a PLAY row"
    );
}

/// The LINK panel's rows are a settings list: up to PLAY and over to Online brings NAME,
/// PASSWORD and SERVER; A on NAME or PASSWORD types it, START keeps it; SERVER steps the relays.
#[test]
fn the_link_rows_move_and_change_as_settings_do() {
    let (mut app, _d) = playing_on(Core::Gpsp);
    app.apply(Action::GameMenu);
    app.apply(Action::GbaDown(Btn::Up));
    app.apply(Action::GbaDown(Btn::Up));
    app.apply(Action::GbaDown(Btn::Right));
    let view = app.link_view().unwrap();
    assert_eq!(view.online, Some(true), "PLAY did not go online");
    let rows: Vec<LinkField> = view.fields.iter().map(|(f, _)| *f).collect();
    assert_eq!(
        rows,
        [
            LinkField::Play,
            LinkField::Role,
            LinkField::Name,
            LinkField::Password,
            LinkField::Server
        ]
    );
    assert_eq!(view.lit, Some(0));

    // down to PASSWORD: A edits rather than links
    app.apply(Action::GbaDown(Btn::Down));
    app.apply(Action::GbaDown(Btn::Down));
    app.apply(Action::GbaDown(Btn::Down));
    assert_eq!(app.link_view().unwrap().lit, Some(3));
    assert_eq!(app.link_bar_shown(), Some((LinkActions::Edit, 0)));
    assert!(app.link_hints().is_empty(), "◀▶ offered on a typed row");
    app.apply(Action::GbaDown(Btn::A));
    assert!(
        app.typing().is_some(),
        "A on PASSWORD did not raise the keyboard"
    );
    app.apply(Action::GbaDown(Btn::A));
    app.apply(Action::GbaDown(Btn::Start));
    assert!(
        app.typing().is_none(),
        "START did not put the keyboard away"
    );
    let password = app.link_view().unwrap().fields[3].1.clone();
    assert!(
        matches!(password, RowValue::Name(ref p) if p.len() == 1),
        "the typed password was not kept: {password:?}"
    );
    assert_eq!(app.game_menu(), Some(GameMenu::Pick(LinkRow::Host)));

    // B on an emptied keyboard leaves it, keeping what was there
    app.apply(Action::GbaDown(Btn::A));
    app.apply(Action::GbaDown(Btn::B));
    app.apply(Action::GbaDown(Btn::B));
    assert!(
        app.typing().is_none(),
        "B on an empty keyboard did not leave it"
    );
    assert_eq!(app.link_view().unwrap().fields[3].1, password);

    // SERVER steps through the relays
    app.apply(Action::GbaDown(Btn::Down));
    let server = |app: &App| app.link_view().unwrap().fields[4].1.clone();
    let before = server(&app);
    app.apply(Action::GbaDown(Btn::Right));
    assert_ne!(server(&app), before, "◀▶ on SERVER changed nothing");
    app.apply(Action::GbaDown(Btn::Left));
    assert_eq!(server(&app), before);

    // back to Local: MODE again in place of the online rows
    for _ in 0..4 {
        app.apply(Action::GbaDown(Btn::Up));
    }
    app.apply(Action::GbaDown(Btn::Left));
    let rows: Vec<LinkField> = app
        .link_view()
        .unwrap()
        .fields
        .iter()
        .map(|(f, _)| *f)
        .collect();
    assert_eq!(
        rows,
        [
            LinkField::Play,
            LinkField::With,
            LinkField::Role,
            LinkField::Mode
        ]
    );
}

fn rows(app: &App) -> Vec<LinkField> {
    app.link_view()
        .unwrap()
        .fields
        .iter()
        .map(|(f, _)| *f)
        .collect()
}

fn value(app: &App, field: LinkField) -> Option<RowValue> {
    app.link_view()
        .unwrap()
        .fields
        .into_iter()
        .find(|(f, _)| *f == field)
        .map(|(_, v)| v)
}

/// Joining online, the room's PASSWORD and SERVER are the host's to set, not the joiner's: the
/// rows are ROLE and NAME, and ADDRESS waits under ADVANCED for joining past the lobby.
#[test]
fn joining_online_asks_for_no_password_and_keeps_the_address_under_advanced() {
    let (mut app, _d) = playing_on(Core::Gpsp);
    app.apply(Action::GameMenu);
    app.apply(Action::GbaDown(Btn::Right));
    app.apply(Action::GbaDown(Btn::Y));
    assert_eq!(app.game_menu(), Some(GameMenu::Pick(LinkRow::Join)));
    assert_eq!(
        rows(&app),
        [
            LinkField::Play,
            LinkField::Role,
            LinkField::Name,
            LinkField::Advanced
        ]
    );
    assert_eq!(
        app.link_view().unwrap().detail.as_deref(),
        Some("Uses RetroArch netplay"),
        "online did not say it goes through RetroArch"
    );

    // ADVANCED on brings ADDRESS, which types on the keyboard
    app.apply(Action::GbaDown(Btn::Down));
    app.apply(Action::GbaDown(Btn::Down));
    app.apply(Action::GbaDown(Btn::Right));
    assert_eq!(
        value(&app, LinkField::Advanced),
        Some(RowValue::Setting(true))
    );
    assert_eq!(
        value(&app, LinkField::Address),
        Some(RowValue::Said("None"))
    );
    app.apply(Action::GbaDown(Btn::Down));
    assert_eq!(app.link_bar_shown(), Some((LinkActions::Edit, 0)));
    app.apply(Action::GbaDown(Btn::A));
    let prompt = app.typing().map(|t| t.prompt);
    assert!(
        prompt.as_deref().is_some_and(|p| p.contains("55435")),
        "{prompt:?}"
    );
    app.apply(Action::GbaDown(Btn::A));
    app.apply(Action::GbaDown(Btn::Start));
    assert!(matches!(
        value(&app, LinkField::Address),
        Some(RowValue::Name(ref a)) if a.len() == 1
    ));

    // hosting online has the room's PASSWORD and SERVER back, and no ADVANCED
    for _ in 0..3 {
        app.apply(Action::GbaDown(Btn::Up));
    }
    app.apply(Action::GbaDown(Btn::Left));
    assert_eq!(
        rows(&app),
        [
            LinkField::Play,
            LinkField::Role,
            LinkField::Name,
            LinkField::Password,
            LinkField::Server
        ]
    );
}

/// Local, WITH RetroArch links with RetroArch on this Wi-Fi through its netplay: a host has
/// NAME and PASSWORD, one who joins NAME alone, and MODE goes, the cable being netplay's.
#[test]
fn with_retroarch_links_through_its_netplay_on_this_wifi() {
    let (mut app, _d) = playing_on(Core::Gpsp);
    app.apply(Action::GameMenu);
    app.apply(Action::GbaDown(Btn::Up));
    app.apply(Action::GbaDown(Btn::Right));
    assert_eq!(
        value(&app, LinkField::With),
        Some(RowValue::Choice("RetroArch"))
    );
    assert_eq!(
        rows(&app),
        [
            LinkField::Play,
            LinkField::With,
            LinkField::Role,
            LinkField::Name,
            LinkField::Password
        ]
    );
    assert_eq!(
        app.link_view().unwrap().online,
        Some(false),
        "WITH went online"
    );
    assert_eq!(
        app.link_view().unwrap().detail.as_deref(),
        Some("RetroArch netplay over Wi-Fi")
    );
    app.apply(Action::GbaDown(Btn::Down));
    app.apply(Action::GbaDown(Btn::Right));
    assert_eq!(
        rows(&app),
        [
            LinkField::Play,
            LinkField::With,
            LinkField::Role,
            LinkField::Name
        ]
    );
    // SELECT, MODE's own key, cannot take the link off the cable netplay carries
    app.apply(Action::GbaDown(Btn::Select));
    assert_eq!(app.link_view().unwrap().kind, LinkKind::Cable);
    assert!(app.refusal_active(app.now()), "SELECT was not refused");
}

/// FireRed, LeafGreen and Emerald have a third WITH, Switch: the handheld hosts a room a
/// Switch's FireRed or LeafGreen joins, or joins a Switch's, on the wireless adapter, so ROLE
/// and MODE go; SELECT cannot put the cable back, and A without the player's prod.keys says
/// where to put them.
#[test]
fn with_switch_hosts_on_the_adapter_and_needs_prod_keys() {
    let d = common::tmp_root_with_carts(&["Zzz"]);
    common::write_retail_header(&d, "Pokemon Emerald", "POKEMON EMER", "BPEE");
    let mut app = seated_on_gpsp(&d);
    app.apply(Action::GameMenu);
    assert_eq!(app.link_view().unwrap().kind, LinkKind::Wireless);
    app.apply(Action::GbaDown(Btn::Up));
    // backwards from omega-zero, past RetroArch
    app.apply(Action::GbaDown(Btn::Left));
    assert_eq!(
        value(&app, LinkField::With),
        Some(RowValue::Choice("Switch"))
    );
    assert_eq!(rows(&app), [LinkField::Play, LinkField::With]);
    assert_eq!(
        app.link_view().unwrap().detail.as_deref(),
        Some("With FireRed or LeafGreen")
    );
    app.set_link_sprites(fake_link_sprites());
    assert_eq!(
        drawn_texes(&app),
        (false, true),
        "a Switch, not the adapter"
    );
    select(&mut app);
    assert_eq!(app.link_view().unwrap().kind, LinkKind::Wireless);
    assert!(app.refusal_active(app.now()), "SELECT was not refused");

    // through RetroArch, which takes the cable, and back to Switch, which takes the adapter
    app.apply(Action::GbaDown(Btn::Right));
    assert_eq!(
        value(&app, LinkField::With),
        Some(RowValue::Choice("Proto-Zero"))
    );
    assert_eq!(
        drawn_texes(&app),
        (true, false),
        "the adapter again, with Proto-Zero"
    );
    app.apply(Action::GbaDown(Btn::Right));
    assert_eq!(app.link_view().unwrap().kind, LinkKind::Cable);
    app.apply(Action::GbaDown(Btn::Right));
    assert_eq!(app.link_view().unwrap().kind, LinkKind::Wireless);
    assert_eq!(
        value(&app, LinkField::With),
        Some(RowValue::Choice("Switch"))
    );

    app.apply(Action::GbaDown(Btn::A));
    let deadline = Instant::now() + BAIL;
    while !matches!(app.game_menu(), Some(GameMenu::Failed { .. })) {
        if app.take_link_reload().is_some() {
            app.link_reload_done();
        }
        app.update(1.0 / 60.0);
        std::thread::sleep(Duration::from_millis(1));
        assert!(
            Instant::now() < deadline,
            "never failed: {:?}",
            app.game_menu()
        );
    }
    assert!(matches!(
        app.game_menu(),
        Some(GameMenu::Failed {
            role: LinkRow::Host,
            fail: LinkFail::Keys,
            ..
        })
    ));
    assert_eq!(LinkFail::Keys.line(), "Needs prod.keys from your Switch");
    assert_eq!(
        LinkActions::of(app.game_menu().unwrap()),
        LinkActions::Keys,
        "the bar offers to add the file"
    );
}

/// A radio that says it has joined a home network as soon as it is asked anything.
#[derive(Clone, Default)]
struct JoinedRadio(Arc<std::sync::Mutex<Vec<omega_zero::wifi::WifiNews>>>);

impl omega_zero::wifi::WifiJobs for JoinedRadio {
    fn present(&self) -> bool {
        true
    }

    fn ask(&mut self, _job: omega_zero::wifi::WifiJob) {}

    fn news(&mut self) -> Vec<omega_zero::wifi::WifiNews> {
        std::mem::take(&mut self.0.lock().unwrap())
    }
}

/// Emerald seated on gpSP, the link screen up with Switch picked, A pressed with no prod.keys
/// on the card and the link failed for it.
fn switch_without_keys(d: &TempDir, online: bool) -> App {
    common::write_retail_header(d, "Pokemon Emerald", "POKEMON EMER", "BPEE");
    if online {
        // Wi-Fi left on, as a handheld that joined its home network before
        let mut state = omega_store::read_app_state(d.path());
        state.wifi = true;
        write_app_state(d.path(), &state).unwrap();
    }
    let mut app = seated_on_gpsp(d);
    if online {
        let radio = JoinedRadio::default();
        radio
            .0
            .lock()
            .unwrap()
            .push(omega_zero::wifi::WifiNews::Status(
                omega_zero::wifi::Status {
                    enabled: true,
                    state: "COMPLETED".into(),
                    ssid: Some(b"Home".to_vec()),
                    ip: Some("192.168.1.20".into()),
                    ..omega_zero::wifi::Status::default()
                },
            ));
        app.set_wifi_jobs(Box::new(radio));
        app.use_setup_address("127.0.0.1".parse().unwrap());
        app.tick_ms(app.now() + 16);
    }
    app.apply(Action::GameMenu);
    app.apply(Action::GbaDown(Btn::Up));
    app.apply(Action::GbaDown(Btn::Left));
    assert_eq!(
        value(&app, LinkField::With),
        Some(RowValue::Choice("Switch"))
    );
    app.apply(Action::GbaDown(Btn::A));
    let deadline = Instant::now() + BAIL;
    while !matches!(
        app.game_menu(),
        Some(GameMenu::Failed {
            fail: LinkFail::Keys,
            ..
        })
    ) {
        app.update(1.0 / 60.0);
        std::thread::sleep(Duration::from_millis(1));
        assert!(Instant::now() < deadline, "{:?}", app.game_menu());
    }
    app
}

/// Without prod.keys, the failed link's bar says B CLOSE and A ADD FILE; A opens ADD
/// PROD.KEYS over the game, which with no Wi-Fi says to join one, and B comes back to the
/// link screen with Switch still picked.
#[test]
fn without_prod_keys_a_adds_the_file_and_b_comes_back_to_the_link_screen() {
    let d = common::tmp_root_with_carts(&["Zzz"]);
    let mut app = switch_without_keys(&d, false);
    assert_eq!(LinkActions::Keys.action(Side::Left), ("CLOSE", "B"));
    assert_eq!(LinkActions::Keys.action(Side::Right), ("ADD FILE", "A"));
    app.apply(Action::GbaDown(Btn::A));
    assert!(app.game_menu().is_none(), "the link screen gave way");
    let view = app.pause_view().expect("ADD PROD.KEYS is up at once");
    assert_eq!(view.title, "ADD PROD.KEYS");
    assert!(
        view.note.starts_with("Join a Wi-Fi network first"),
        "{}",
        view.note
    );
    assert!(view.qr.is_none() && view.web.is_none());
    app.apply(Action::GbaDown(Btn::B));
    assert!(app.pause_view().is_none());
    assert!(matches!(app.game_menu(), Some(GameMenu::Pick(_))));
    assert_eq!(
        value(&app, LinkField::With),
        Some(RowValue::Choice("Switch"))
    );
}

/// On a Wi-Fi, ADD PROD.KEYS serves the setup's page with its QR code and address; a
/// prod.keys sent to it lands in BIOS/, the note says so, and the page's "I'm done" goes back
/// to the link screen.
#[test]
fn on_wifi_add_prod_keys_takes_the_file_from_a_phone() {
    use std::io::{Read, Write};
    let d = common::tmp_root_with_carts(&["Zzz"]);
    let mut app = switch_without_keys(&d, true);
    app.apply(Action::GbaDown(Btn::A));
    let view = app.pause_view().unwrap();
    assert!(view.qr.is_some(), "no QR code: {}", view.note);
    assert!(view
        .web
        .as_deref()
        .is_some_and(|w| w.starts_with("or go to ")));
    assert!(view.note.starts_with("Send prod.keys"), "{}", view.note);
    let url = app.keys_url().unwrap();
    let ask = |method: &str, path: &str, cookie: &str, body: &[u8]| -> String {
        let rest = url.strip_prefix("http://").unwrap();
        let (host, base) = rest.split_at(rest.find('/').unwrap());
        let mut s = std::net::TcpStream::connect(host).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        write!(
            s,
            "{method} {base}{path} HTTP/1.1\r\nHost: {host}\r\nCookie: {cookie}\r\nContent-Length: {}\r\n\r\n",
            body.len()
        )
        .unwrap();
        s.write_all(body).unwrap();
        let mut out = String::new();
        let _ = s.read_to_string(&mut out);
        out
    };
    let first = ask("GET", "", "", b"");
    let cookie = first
        .lines()
        .find_map(|l| l.strip_prefix("Set-Cookie: "))
        .and_then(|c| c.split(';').next())
        .expect("a cookie")
        .to_string();
    let keys = omega_switch::keys::NEEDED
        .iter()
        .map(|name| format!("{name} = {}", "0a".repeat(16)))
        .collect::<Vec<_>>()
        .join("\n");
    let sent = ask(
        "PUT",
        &format!("put?name=prod.keys&size={}&offset=0", keys.len()),
        &cookie,
        keys.as_bytes(),
    );
    assert!(sent.starts_with("HTTP/1.1 200"), "{sent}");
    assert!(d.path().join("BIOS/prod.keys").exists());
    app.tick_ms(app.now() + 16);
    assert_eq!(
        app.pause_view().unwrap().note,
        "prod.keys is in place: B, then LINK again"
    );
    assert!(ask("POST", "done", &cookie, b"").starts_with("HTTP/1.1 200"));
    app.tick_ms(app.now() + 16);
    assert!(app.pause_view().is_none(), "still on ADD PROD.KEYS");
    assert!(matches!(app.game_menu(), Some(GameMenu::Pick(_))));
    assert!(app.keys_url().is_none(), "the page still runs");
}

/// A Gen 3 game without the wireless adapter, Ruby here, has no Switch to pick.
#[test]
fn ruby_has_no_switch_to_link_with() {
    let (mut app, _d) = playing_on(Core::Gpsp);
    app.apply(Action::GameMenu);
    app.apply(Action::GbaDown(Btn::Up));
    for want in ["RetroArch", "Proto-Zero", "RetroArch"] {
        app.apply(Action::GbaDown(Btn::Right));
        assert_eq!(value(&app, LinkField::With), Some(RowValue::Choice(want)));
    }
}

fn room(name: &str, password: bool) -> omega_zero::netplay_lobby::Room {
    omega_zero::netplay_lobby::Room {
        username: name.into(),
        game_name: "Pokemon - Emerald Version (USA, Europe)".into(),
        game_crc: 0,
        core_name: "gpSP".into(),
        ip: "127.0.0.1".into(),
        port: 9,
        has_password: password,
        mitm_ip: String::new(),
        mitm_port: 0,
        mitm_session: String::new(),
        connectable: true,
        country: String::new(),
    }
}

/// A room with a password says so when lit, and A asks for the password, naming whose room it
/// is, before it joins; one with none joins straight away.
#[test]
fn a_room_with_a_password_asks_for_it_before_joining() {
    let (mut app, _d) = playing_on(Core::Gpsp);
    app.apply(Action::GameMenu);
    app.show_rooms(vec![room("Ash", true), room("Brock", false)]);
    assert_eq!(
        app.link_view().unwrap().status,
        Some("Has a password: A asks for it")
    );
    app.apply(Action::GbaDown(Btn::A));
    let prompt = app.typing().map(|t| t.prompt);
    assert_eq!(prompt.as_deref(), Some("Password for Ash's room"));
    // B on the empty keyboard puts it away, the rooms still there
    app.apply(Action::GbaDown(Btn::B));
    assert!(app.typing().is_none());
    assert_eq!(app.game_menu(), Some(GameMenu::Rooms { lit: 0 }));

    app.apply(Action::GbaDown(Btn::Down));
    assert_eq!(app.link_view().unwrap().status, None);
    app.apply(Action::GbaDown(Btn::A));
    assert!(
        app.typing().is_none(),
        "a room with no password asked for one"
    );
    assert!(
        matches!(app.game_menu(), Some(GameMenu::Working { .. })),
        "{:?}",
        app.game_menu()
    );
    app.apply(Action::GbaDown(Btn::B));
    settle(&mut app);
}

/// Online with no Wi-Fi joined, A says so rather than reaching for the lobby.
#[test]
fn going_online_with_no_wifi_says_to_join_one() {
    for role in [LinkRow::Host, LinkRow::Join] {
        let (mut app, _d) = playing_on(Core::Gpsp);
        app.apply(Action::GameMenu);
        if role == LinkRow::Join {
            app.apply(Action::GbaDown(Btn::Right));
        }
        app.apply(Action::GbaDown(Btn::Y));
        app.apply(Action::GbaDown(Btn::A));
        assert!(
            matches!(
                app.game_menu(),
                Some(GameMenu::Failed {
                    fail: LinkFail::NoWifi,
                    ..
                })
            ),
            "{role:?} online with no Wi-Fi: {:?}",
            app.game_menu()
        );
        assert_eq!(
            app.link_view().unwrap().status,
            Some("Join a Wi-Fi network first")
        );
    }
}

/// A room's game is printed by what tells it apart: a Pokémon game by its colour, another by
/// its series, and cut to fit beside its host's name.
#[test]
fn a_rooms_game_is_shortened_to_what_tells_it_apart() {
    use omega_zero::link_screen::short_game;
    assert_eq!(
        short_game("Pokemon - Emerald Version (USA, Europe)"),
        "Emerald"
    );
    assert_eq!(
        short_game("Pokemon - FireRed Version (USA, Europe) (Rev 1)"),
        "FireRed"
    );
    assert_eq!(
        short_game("Advance Wars 2 - Black Hole Rising (USA)"),
        "Advance Wars 2"
    );
    assert_eq!(
        short_game("Some Very Long Game Name Indeed"),
        "Some Very Lon…"
    );
    assert_eq!(short_game(""), "");
}
