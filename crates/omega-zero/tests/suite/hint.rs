//! Game Hint in the in-game menu: its two ways to ask, Ask on Phone's page and the QR code that
//! opens it, served on this computer only, and Ask AI with a stand-in for the service; and
//! Settings › Gameplay › Game Hints, where the service, its key and the phone's chat app are
//! picked. Nothing here reaches the network.

use std::sync::{Arc, Mutex};

use omega_input::{Action, Btn};
use omega_store::{read_app_state, AppState};
use omega_zero::app::{App, Phase};
use omega_zero::hint_ai::{keyed, Ask, Provider};
use omega_zero::nav::Dir;
use omega_zero::options::{OptionRow, OptionsPage, OptionsScreen};
use omega_zero::pause_menu::{PausePage, PauseRow, MENU_REVEAL_MS};

use crate::common::{app_playing_as, tmp_root_with_carts};

fn press(a: &mut App, btn: Btn) {
    a.apply(Action::GbaDown(btn));
    a.apply(Action::GbaUp(btn));
    a.finish_slide();
}

fn open_menu(a: &mut App) {
    let now = a.now();
    a.apply(Action::QuickMenu);
    a.tick_ms(now + MENU_REVEAL_MS);
}

fn rows(a: &App) -> Vec<PauseRow> {
    a.pause_view()
        .map(|v| v.lines.iter().map(|l| l.row).collect())
        .unwrap_or_default()
}

fn page(a: &App) -> Option<PausePage> {
    a.pause_page()
}

/// The cursor down to `row` on the page up, and A on it.
fn choose(a: &mut App, row: PauseRow) {
    for _ in 0..12 {
        let view = a.pause_view().expect("the menu is not up");
        if view.lines[view.lit].row == row {
            return press(a, Btn::A);
        }
        press(a, Btn::Down);
    }
    panic!("no {row:?} in {:?}", rows(a));
}

/// Emerald in play, Game Hint's page open; `state` is the card's state but for the cart.
fn on_hint_page(state: AppState) -> (tempfile::TempDir, App) {
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut a = app_playing_as(d.path(), state);
    open_menu(&mut a);
    choose(&mut a, PauseRow::Hint);
    assert_eq!(page(&a), Some(PausePage::Hint));
    (d, a)
}

/// GET `url` from the handheld's page server, the answer whole.
fn get(url: &str) -> String {
    use std::io::{Read, Write};
    let rest = url.strip_prefix("http://").unwrap();
    let (host, path) = rest.split_at(rest.find('/').unwrap());
    let mut s = std::net::TcpStream::connect(host).unwrap();
    write!(s, "GET {path} HTTP/1.1\r\nHost: {host}\r\n\r\n").unwrap();
    let mut out = Vec::new();
    s.read_to_end(&mut out).unwrap();
    String::from_utf8_lossy(&out).into_owned()
}

/// Game Hint's page, the handheld standing as though on the Wi-Fi.
fn on_hint_page_online(state: AppState) -> (tempfile::TempDir, App) {
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut a = app_playing_as(d.path(), state);
    a.use_hint_address("127.0.0.1".parse().unwrap());
    open_menu(&mut a);
    choose(&mut a, PauseRow::Hint);
    (d, a)
}

#[test]
fn game_hint_asks_from_the_screen_with_no_retroachievements_needed() {
    let (_d, a) = on_hint_page(AppState::default());
    assert_eq!(rows(&a), [PauseRow::HintPhone, PauseRow::HintAi]);
    let view = a.pause_view().unwrap();
    assert_eq!(view.title, "GAME HINT");
    let hint = a.hint().expect("nothing was read");
    assert_eq!(hint.game, "Emerald");
    assert_eq!(hint.system, "Game Boy Advance");
    assert_eq!(view.lines[0].label, "Ask on Phone");
    assert_eq!(view.lines[0].value, None, "Ask on Phone has an app to pick");
}

#[test]
fn ask_on_phone_stands_faint_off_the_wifi_and_says_so() {
    let (_d, mut a) = on_hint_page(AppState::default());
    let view = a.pause_view().unwrap();
    assert!(view.lines[0].dim);
    assert_eq!(
        view.note,
        "Join a Wi-Fi network first: your phone gets the screenshot from the handheld"
    );
    press(&mut a, Btn::A);
    assert_eq!(
        page(&a),
        Some(PausePage::Hint),
        "refused: still on the page"
    );
    assert!(a.phone_page_url().is_none());
}

#[test]
fn ask_ai_stands_faint_without_a_key_and_says_where_one_goes() {
    let (d, mut a) = on_hint_page(AppState::default());
    let line = |a: &App| {
        let view = a.pause_view().unwrap();
        view.lines
            .into_iter()
            .find(|l| l.row == PauseRow::HintAi)
            .unwrap()
    };
    assert!(line(&a).dim);
    assert_eq!(line(&a).value.as_deref(), Some("NONE"));
    choose(&mut a, PauseRow::HintAi);
    // refused: still on the page
    assert_eq!(page(&a), Some(PausePage::Hint));
    assert!(a
        .pause_view()
        .unwrap()
        .note
        .contains("Settings › Gameplay › Game Hints"));
    // Right picks Gemini, still with no key
    press(&mut a, Btn::Right);
    assert_eq!(line(&a).value.as_deref(), Some("GEMINI"));
    assert!(line(&a).dim);
    assert_eq!(
        a.pause_view().unwrap().note,
        "No Gemini API key: add one in Settings › Gameplay › Game Hints (free tier)"
    );
    assert_eq!(read_app_state(d.path()).hint_ai, "gemini");
    // a key for Claude, a step on: Ask AI stands as any row
    key_on_card(&d, Provider::Claude, "sk-ant-test");
    press(&mut a, Btn::Right);
    assert_eq!(line(&a).value.as_deref(), Some("CLAUDE"));
    assert!(!line(&a).dim);
    // Left from Gemini goes round to the last
    press(&mut a, Btn::Left);
    press(&mut a, Btn::Left);
    assert_eq!(line(&a).value.as_deref(), Some("OPENROUTER"));
}

#[test]
fn ask_on_phone_has_no_app_to_pick_for_its_page_offers_them_all() {
    let (_d, mut a) = on_hint_page_online(AppState::default());
    let view = a.pause_view().unwrap();
    assert_eq!(view.lines[view.lit].row, PauseRow::HintPhone);
    assert_eq!(view.lines[view.lit].value, None);
    assert!(view.note.contains("the AI apps"), "{}", view.note);
    assert!(
        omega_zero::pause_menu::wrapped_all(&view.note, omega_zero::pause_menu::note_room()).len()
            <= view.note_lines,
        "the note is cut short: {}",
        view.note
    );
    press(&mut a, Btn::Right);
    let view = a.pause_view().unwrap();
    assert_eq!(
        view.lines[view.lit].row,
        PauseRow::HintPhone,
        "Right moved off the row"
    );
    assert_eq!(view.lines[view.lit].value, None);
}

#[test]
fn ask_on_phone_serves_a_page_with_the_question_that_its_qr_code_opens() {
    let (_d, mut a) = on_hint_page_online(AppState::default());
    choose(&mut a, PauseRow::HintPhone);
    assert_eq!(page(&a), Some(PausePage::HintPhone));
    let view = a.pause_view().unwrap();
    let qr = view.qr.expect("no QR code");
    assert!(qr.size >= 21 && qr.size <= omega_zero::hint::QR_MAX);
    assert!(view.note.contains("Scan it"), "{}", view.note);
    assert!(
        omega_zero::pause_menu::wrapped_all(&view.note, omega_zero::pause_menu::note_room()).len()
            <= view.note_lines,
        "the note is cut short: {}",
        view.note
    );
    let url = a.phone_page_url().expect("no page served").to_string();
    assert_eq!(Some(qr), omega_zero::hint::Qr::of(&url));
    let html = get(&url);
    assert!(html.starts_with("HTTP/1.1 200"), "{html}");
    assert!(html.contains("I&#39;m playing Emerald on the Game Boy Advance."));
    // every chat app, each a button
    for chat in omega_zero::hint::Chat::ALL {
        assert!(
            html.contains(&format!("Ask {}</a>", chat.name())),
            "{chat:?}"
        );
    }
    assert!(html.contains("https://gemini.google.com/app"));
    // B goes back to the page, on Ask on Phone
    press(&mut a, Btn::B);
    assert_eq!(page(&a), Some(PausePage::Hint));
    assert_eq!(
        a.pause_view().map(|v| v.lines[v.lit].row),
        Some(PauseRow::HintPhone)
    );
    // the menu closed, the page is no longer served
    a.apply(Action::QuickMenu);
    assert!(a.phone_page_url().is_none());
}

/// The card's key for `provider`, written as a computer would.
fn key_on_card(d: &tempfile::TempDir, provider: Provider, key: &str) {
    omega_zero::hint_ai::keep(d.path(), provider, "key", key).unwrap();
}

#[test]
fn ask_ai_sends_the_question_with_the_key_and_shows_the_answer() {
    let d = tmp_root_with_carts(&["Emerald"]);
    key_on_card(&d, Provider::Gemini, "AIza-test");
    let mut a = app_playing_as(
        d.path(),
        AppState {
            hint_ai: "gemini".into(),
            ..AppState::default()
        },
    );
    let asked: Arc<Mutex<Vec<Ask>>> = Arc::default();
    let seen = asked.clone();
    let answer = (1..=40)
        .map(|i| format!("Step {i} of the way."))
        .collect::<Vec<_>>()
        .join(" ");
    a.use_hint_asker(move |ask| {
        seen.lock().unwrap().push(ask.clone());
        Ok(answer.clone())
    });
    open_menu(&mut a);
    choose(&mut a, PauseRow::Hint);
    assert_eq!(rows(&a).last(), Some(&PauseRow::HintAi));
    choose(&mut a, PauseRow::HintAi);
    assert_eq!(page(&a), Some(PausePage::HintAnswer));
    let start = std::time::Instant::now();
    while a.hint_answer_text().starts_with("Asking") {
        assert!(start.elapsed().as_secs() < 5, "no answer came");
        let now = a.now();
        a.tick_ms(now + 16);
    }
    let ask = asked.lock().unwrap()[0].clone();
    assert_eq!(ask.provider, Provider::Gemini);
    assert_eq!(ask.key, "AIza-test");
    assert!(ask.question.contains("Emerald"), "{}", ask.question);
    let view = a.pause_view().unwrap();
    let shown = view.answer.expect("no answer shown");
    assert_eq!(shown.len(), omega_zero::hint_menu::ANSWER_LINES);
    assert!(shown[0].starts_with("Step 1 "), "{shown:?}");
    // the answer is longer than the panel: Down scrolls it, Up back
    press(&mut a, Btn::Down);
    assert_ne!(a.pause_view().unwrap().answer.unwrap()[0], shown[0]);
    press(&mut a, Btn::Up);
    assert_eq!(a.pause_view().unwrap().answer.unwrap()[0], shown[0]);
    // kept: Last Answer shows it again, not asked anew
    press(&mut a, Btn::B);
    assert_eq!(rows(&a).last(), Some(&PauseRow::HintLast));
    choose(&mut a, PauseRow::HintLast);
    assert_eq!(page(&a), Some(PausePage::HintAnswer));
    assert_eq!(a.pause_view().unwrap().answer.unwrap()[0], shown[0]);
    assert_eq!(asked.lock().unwrap().len(), 1);
}

/// The AI's answer, waited for.
fn answered(a: &mut App) -> String {
    let start = std::time::Instant::now();
    while a.hint_answer_text().starts_with("Asking") {
        assert!(start.elapsed().as_secs() < 5, "no answer came");
        let now = a.now();
        a.tick_ms(now + 16);
    }
    a.hint_answer_text()
}

#[test]
fn the_last_answer_is_kept_through_the_menu_and_a_restart_until_asked_anew() {
    let d = tmp_root_with_carts(&["Emerald"]);
    key_on_card(&d, Provider::Gemini, "AIza-test");
    let state = AppState {
        hint_ai: "gemini".into(),
        ..AppState::default()
    };
    let mut a = app_playing_as(d.path(), state.clone());
    let asked = Arc::new(Mutex::new(0));
    let count = asked.clone();
    a.use_hint_asker(move |_| {
        let mut n = count.lock().unwrap();
        *n += 1;
        Ok(format!("Answer {n}"))
    });
    open_menu(&mut a);
    choose(&mut a, PauseRow::Hint);
    // nothing asked yet: no Last Answer
    assert!(!rows(&a).contains(&PauseRow::HintLast));
    choose(&mut a, PauseRow::HintAi);
    assert_eq!(answered(&mut a), "Answer 1");
    // the menu closed and opened again: still there
    a.apply(Action::QuickMenu);
    open_menu(&mut a);
    choose(&mut a, PauseRow::Hint);
    press(&mut a, Btn::Down);
    let note = a.pause_view().unwrap().note;
    assert_eq!(
        note,
        "Asks anew from a screenshot, in place of the last answer"
    );
    choose(&mut a, PauseRow::HintLast);
    assert_eq!(a.hint_answer_text(), "Answer 1");
    // Ask AI asks anew, and its answer takes the last one's place
    press(&mut a, Btn::B);
    choose(&mut a, PauseRow::HintAi);
    assert_eq!(answered(&mut a), "Answer 2");
    assert_eq!(*asked.lock().unwrap(), 2);
    a.apply(Action::QuickMenu);

    // kept on the card: a restart shows it too
    drop(a);
    let mut a = app_playing_as(d.path(), state);
    open_menu(&mut a);
    choose(&mut a, PauseRow::Hint);
    choose(&mut a, PauseRow::HintLast);
    assert_eq!(a.hint_answer_text(), "Answer 2");
    assert_eq!(
        omega_zero::hint_ai::last_answer(d.path(), "Emerald"),
        Some((Provider::Gemini, "Answer 2".to_string()))
    );
    // another game's is not this one's
    assert_eq!(omega_zero::hint_ai::last_answer(d.path(), "Fusion"), None);
    // its note fits the page's lines, the longest service named
    let longest = "What OpenRouter said last time, kept until you ask again";
    let room = omega_zero::pause_menu::note_room();
    assert!(omega_zero::pause_menu::wrapped_all(longest, room).len() <= 3);
}

#[test]
fn a_question_still_out_as_the_menu_closes_is_answered_and_kept() {
    let d = tmp_root_with_carts(&["Emerald"]);
    key_on_card(&d, Provider::Gemini, "AIza-test");
    let mut a = app_playing_as(
        d.path(),
        AppState {
            hint_ai: "gemini".into(),
            ..AppState::default()
        },
    );
    // the service answers only once let
    let (go, wait) = std::sync::mpsc::channel::<()>();
    let wait = Mutex::new(wait);
    a.use_hint_asker(move |_| {
        wait.lock().unwrap().recv().unwrap();
        Ok("Surf east of the lake.".to_string())
    });
    open_menu(&mut a);
    choose(&mut a, PauseRow::Hint);
    choose(&mut a, PauseRow::HintAi);
    assert!(a.hint_answer_text().starts_with("Asking"));
    // the menu closed while it is asked, and the game played on
    a.apply(Action::QuickMenu);
    assert!(a.pause_view().is_none());
    go.send(()).unwrap();
    let start = std::time::Instant::now();
    while omega_zero::hint_ai::last_answer(d.path(), "Emerald").is_none() {
        assert!(start.elapsed().as_secs() < 5, "the answer was not kept");
        let now = a.now();
        a.tick_ms(now + 16);
    }
    open_menu(&mut a);
    choose(&mut a, PauseRow::Hint);
    choose(&mut a, PauseRow::HintLast);
    assert_eq!(a.hint_answer_text(), "Surf east of the lake.");
}

#[test]
fn a_refused_question_leaves_the_last_answer_as_it_was() {
    let d = tmp_root_with_carts(&["Emerald"]);
    key_on_card(&d, Provider::Gemini, "AIza-test");
    omega_zero::hint_ai::keep_last_answer(d.path(), "Emerald", Provider::Gemini, "Go north.")
        .unwrap();
    let mut a = app_playing_as(
        d.path(),
        AppState {
            hint_ai: "gemini".into(),
            ..AppState::default()
        },
    );
    a.use_hint_asker(|_| Err("quota".to_string()));
    open_menu(&mut a);
    choose(&mut a, PauseRow::Hint);
    choose(&mut a, PauseRow::HintAi);
    assert_eq!(answered(&mut a), "Gemini could not answer: quota");
    press(&mut a, Btn::B);
    choose(&mut a, PauseRow::HintLast);
    assert_eq!(a.hint_answer_text(), "Go north.");
}

#[test]
fn a_refused_question_says_why() {
    let d = tmp_root_with_carts(&["Emerald"]);
    key_on_card(&d, Provider::Claude, "sk-ant-test");
    let mut a = app_playing_as(
        d.path(),
        AppState {
            hint_ai: "claude".into(),
            ..AppState::default()
        },
    );
    a.use_hint_asker(|_| Err("invalid x-api-key".to_string()));
    open_menu(&mut a);
    choose(&mut a, PauseRow::Hint);
    choose(&mut a, PauseRow::HintAi);
    let start = std::time::Instant::now();
    while a.hint_answer_text().starts_with("Asking") {
        assert!(start.elapsed().as_secs() < 5, "no answer came");
        let now = a.now();
        a.tick_ms(now + 16);
    }
    assert_eq!(
        a.hint_answer_text(),
        "Claude could not answer: invalid x-api-key"
    );
}

/// Settings › Gameplay › Game Hints, open.
fn on_hints_settings() -> (tempfile::TempDir, App) {
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut a = crate::common::boot(d.path());
    a.go(
        Phase::Options(OptionsScreen::new(OptionsPage::Gameplay)),
        Dir::Deeper,
    );
    a.finish_slide();
    while !matches!(a.phase(), Phase::Options(s) if s.row == OptionRow::GameHints) {
        press(&mut a, Btn::Down);
    }
    press(&mut a, Btn::A);
    assert!(matches!(a.phase(), Phase::Options(s) if s.page == OptionsPage::Hints));
    (d, a)
}

fn to_row(a: &mut App, row: OptionRow) {
    while !matches!(a.phase(), Phase::Options(s) if s.row == row) {
        press(a, Btn::Down);
    }
}

#[test]
fn game_hints_picks_the_ai_and_keeps_its_key_typed_on_the_keyboard() {
    let (d, mut a) = on_hints_settings();
    assert_eq!(a.option_text(OptionRow::HintAi), "OFF");
    assert_eq!(a.option_text(OptionRow::HintFree), "GEMINI");
    // the free tier's row picks Gemini
    to_row(&mut a, OptionRow::HintFree);
    press(&mut a, Btn::A);
    assert_eq!(a.option_text(OptionRow::HintAi), "GEMINI");
    assert_eq!(read_app_state(d.path()).hint_ai, "gemini");
    assert_eq!(a.option_text(OptionRow::HintKey), "ADD");
    assert_eq!(a.option_text(OptionRow::HintModel), "gemini-flash-latest");
    // A on API Key off the Wi-Fi: the keyboard, which takes a key longer than a passphrase
    to_row(&mut a, OptionRow::HintKey);
    let note = a.options_view().unwrap().note;
    assert!(note.contains("aistudio.google.com/apikey"), "{note}");
    press(&mut a, Btn::A);
    let typing = a.typing().expect("no keyboard");
    assert_eq!(typing.prompt, "Your Gemini API key");
    for _ in 0..100 {
        press(&mut a, Btn::A);
    }
    assert_eq!(a.typing().unwrap().keys.text.len(), 100);
    press(&mut a, Btn::Start);
    assert!(a.typing().is_none());
    assert_eq!(keyed(d.path(), Provider::Gemini).key.len(), 100);
    // a key saved, the note says so and how to change it, and the bar offers Y CLEAR
    let note = a.options_view().unwrap().note;
    assert_eq!(note, "Key saved: A changes it");
    assert_eq!(a.bar_hints(a.phase()), [omega_zero::screens::bar::CLEAR]);
    assert_eq!(
        omega_zero::pause_menu::wrapped_all(&note, omega_zero::pause_menu::note_room()).len(),
        1
    );
    assert_eq!(a.option_text(OptionRow::HintKey), "CHANGE");
    // Y clears it
    press(&mut a, Btn::Y);
    assert_eq!(a.option_text(OptionRow::HintKey), "ADD");
    // Left from Gemini goes back to off, Right on through the services
    to_row(&mut a, OptionRow::HintAi);
    press(&mut a, Btn::Left);
    assert_eq!(a.option_text(OptionRow::HintAi), "OFF");
    press(&mut a, Btn::Left);
    assert_eq!(a.option_text(OptionRow::HintAi), "OPENROUTER");
}

/// `body` posted to `url`, as a phone's browser posts a form.
fn post(url: &str, body: &str) -> String {
    use std::io::{Read, Write};
    let rest = url.strip_prefix("http://").unwrap();
    let (host, path) = rest.split_at(rest.find('/').unwrap());
    let mut s = std::net::TcpStream::connect(host).unwrap();
    write!(
        s,
        "POST {path} HTTP/1.1\r\nHost: {host}\r\n\
         Content-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut out = Vec::new();
    s.read_to_end(&mut out).unwrap();
    String::from_utf8_lossy(&out).into_owned()
}

/// GAME HINTS on API Key with Gemini picked, the handheld standing as though on the Wi-Fi.
fn on_api_key_online() -> (tempfile::TempDir, App) {
    let (d, mut a) = on_hints_settings();
    a.use_hint_address("127.0.0.1".parse().unwrap());
    to_row(&mut a, OptionRow::HintFree);
    press(&mut a, Btn::A);
    to_row(&mut a, OptionRow::HintKey);
    (d, a)
}

#[test]
fn on_the_wifi_api_key_shows_a_qr_code_for_a_page_the_phone_pastes_the_key_on() {
    let (d, mut a) = on_api_key_online();
    press(&mut a, Btn::A);
    assert!(a.typing().is_none(), "the keyboard opened");
    assert!(matches!(a.phase(), Phase::Options(s) if s.page == OptionsPage::HintKey));
    let view = a.options_view().unwrap();
    assert_eq!(view.title, "PASTE KEY");
    let url = a.key_page_url().expect("no page served").to_string();
    assert_eq!(view.qr, omega_zero::hint::Qr::of(&url));
    assert_eq!(view.note, "Scan it to paste your Gemini key");

    let form = get(&url);
    assert!(form.contains("Gemini API key"), "{form}");
    assert!(form.contains("value=\"gemini-flash-latest\""), "{form}");
    // an empty key is asked for again, and nothing is kept
    let again = post(&format!("{url}save"), "key=&model=gemini-flash-latest");
    assert!(again.contains("Paste the key first"), "{again}");
    a.update(1.0 / 60.0);
    assert!(matches!(a.phase(), Phase::Options(s) if s.page == OptionsPage::HintKey));

    let saved = post(&format!("{url}save"), "key=+AIza-pasted+&model=gemini-pro");
    assert!(saved.contains("Saved"), "{saved}");
    a.update(1.0 / 60.0);
    a.finish_slide();
    assert!(
        matches!(a.phase(), Phase::Options(s) if s.page == OptionsPage::Hints && s.row == OptionRow::HintKey)
    );
    let kept = keyed(d.path(), Provider::Gemini);
    assert_eq!(kept.key, "AIza-pasted");
    assert_eq!(kept.model, "gemini-pro");
    assert_eq!(a.option_text(OptionRow::HintKey), "CHANGE");
    assert!(a.key_page_url().is_none(), "the page is still served");
}

#[test]
fn b_on_paste_key_goes_back_and_stops_the_page() {
    let (d, mut a) = on_api_key_online();
    press(&mut a, Btn::A);
    let url = a.key_page_url().expect("no page served").to_string();
    // its rows are none: Up, Down and A do nothing
    press(&mut a, Btn::Down);
    press(&mut a, Btn::A);
    assert!(matches!(a.phase(), Phase::Options(s) if s.page == OptionsPage::HintKey));
    press(&mut a, Btn::B);
    a.update(1.0 / 60.0);
    assert!(
        matches!(a.phase(), Phase::Options(s) if s.page == OptionsPage::Hints && s.row == OptionRow::HintKey)
    );
    assert!(a.key_page_url().is_none(), "the page is still served");
    assert!(url.contains("127.0.0.1"));
    assert_eq!(keyed(d.path(), Provider::Gemini).key, "", "a key was kept");
}

#[test]
fn friends_settings_say_start_and_menu_open_the_list() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut a = crate::common::boot(d.path());
    a.go(
        Phase::Options(OptionsScreen::new(OptionsPage::Friends)),
        Dir::Deeper,
    );
    a.finish_slide();
    to_row(&mut a, OptionRow::FriendsOpen);
    assert_eq!(a.option_text(OptionRow::FriendsOpen), "START+MENU");
    let note = a.options_view().unwrap().note;
    assert!(note.contains("START+MENU"), "{note}");
    press(&mut a, Btn::A);
    assert!(a.friends_view().is_some(), "A opened no friends list");
}

/// `face` as a PNG in `SCRATCH_PNG_DIR`, where that is set, to look at.
fn keep_png(face: &omega_ui::UndoFace, name: &str) {
    let Ok(dir) = std::env::var("SCRATCH_PNG_DIR") else {
        return;
    };
    let path = format!(
        "{dir}/hint-{name}-{}x{}.png",
        omega_gfx::out_w(),
        omega_gfx::out_h()
    );
    let file = std::fs::File::create(&path).expect("create png");
    let mut e = png::Encoder::new(std::io::BufWriter::new(file), face.w, face.h);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.write_header()
        .expect("png header")
        .write_image_data(&face.rgba)
        .expect("png data");
}

#[test]
fn every_hint_page_fits_the_screen_the_qr_code_whole() {
    use omega_zero::pause_menu::pause_panel_face;
    let (_d, mut a) = on_hint_page_online(AppState::default());
    let pal = omega_ui::kit::palette::palette(0);
    let [_, page_h] = omega_ui::kit::layout::page();
    let face = pause_panel_face(&a.pause_view().unwrap(), pal);
    keep_png(&face, "page");
    assert!(face.h <= page_h, "GAME HINT is {} tall of {page_h}", face.h);
    choose(&mut a, PauseRow::HintPhone);
    let view = a.pause_view().unwrap();
    let qr = view.qr.clone().unwrap();
    // under the note, the address for a computer's browser
    let web = view.web.clone().expect("no address for the web");
    assert!(
        web.starts_with("or go to 127.0.0.1") && web.ends_with(" on the web"),
        "{web}"
    );
    assert!(
        !web.contains("http") && !web.ends_with("/ on the web"),
        "{web}"
    );
    let face = pause_panel_face(&view, pal);
    keep_png(&face, "phone");
    assert!(
        face.h <= page_h,
        "ASK ON PHONE is {} tall of {page_h}",
        face.h
    );
    // the largest code a link may make fits too
    let biggest = omega_zero::hint::Qr {
        size: omega_zero::hint::QR_MAX,
        dark: vec![true; (omega_zero::hint::QR_MAX * omega_zero::hint::QR_MAX) as usize],
    };
    let face = pause_panel_face(
        &omega_zero::pause_menu::PauseView {
            qr: Some(biggest),
            web: Some(omega_zero::pause_menu::web_line(
                "255.255.255.255:65535/abcde",
            )),
            ..view
        },
        pal,
    );
    assert!(
        face.h <= page_h,
        "a {}-module code is {} tall of {page_h}",
        omega_zero::hint::QR_MAX,
        face.h
    );
    assert!(qr.size <= omega_zero::hint::QR_MAX);
}

#[test]
fn paste_key_fits_the_screen_the_qr_code_whole_and_its_note_unclipped() {
    use omega_zero::options::options_panel_face;
    let (_d, mut a) = on_api_key_online();
    press(&mut a, Btn::A);
    let pal = omega_ui::kit::palette::palette(0);
    let [_, page_h] = omega_ui::kit::layout::page();
    let view = a.options_view().unwrap();
    let face = options_panel_face(&view, pal);
    keep_png(&face, "paste_key");
    assert!(face.h <= page_h, "PASTE KEY is {} tall of {page_h}", face.h);
    // the longest service name still fits the note's one line
    let longest = "Scan it to paste your OpenRouter key";
    assert!(
        omega_zero::pause_menu::wrapped_all(longest, omega_zero::pause_menu::note_room()).len()
            == 1
    );
    let web = view.web.clone().expect("no address for the web");
    assert!(web.starts_with("or go to 127.0.0.1"), "{web}");
    // an address on the web's own port fits one line, as the handheld's is; one with a port of
    // its own takes two, never cut short
    use omega_zero::pause_menu::{web_line, web_lines};
    let usual = web_line("255.255.255.255/abcde");
    assert_eq!(web_lines(Some(&usual)), vec![usual.clone()]);
    let long = web_line("255.255.255.255:65535/abcde");
    let room = omega_zero::pause_menu::note_room();
    let lines = web_lines(Some(&long));
    assert_eq!(lines.join(" "), long);
    assert_eq!(lines.len(), 2, "{lines:?}");
    for line in &lines {
        assert!(
            omega_ui::kit::pixel::text_width(line) <= room,
            "{line} runs past {room}"
        );
    }
    // the panel with the largest code and the address on two lines still fits
    let biggest = omega_zero::hint::Qr {
        size: omega_zero::hint::QR_MAX,
        dark: vec![true; (omega_zero::hint::QR_MAX * omega_zero::hint::QR_MAX) as usize],
    };
    let face = options_panel_face(
        &omega_zero::options::OptionsView {
            qr: Some(biggest),
            web: Some(long),
            ..view
        },
        pal,
    );
    assert!(
        face.h <= page_h,
        "PASTE KEY at its largest is {} tall of {page_h}",
        face.h
    );
}
