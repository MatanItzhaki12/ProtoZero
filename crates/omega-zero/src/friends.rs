//! Friends on the handheld: the friends list START and MENU open together, on the shelf or over
//! a game; the small toasts that say when a friend comes online or starts a game; and what
//! omega-zero tells its friends about itself, as Settings › Friends allows.
//!
//! The list and everything said over the network are `omega_friends`'s, on a thread of its own
//! (`omega_friends::Friends`); here is what the screen shows of it and what its buttons do.
//!
//! FRIENDS lists Add Friend, then requests to accept, then friends, those online first, then
//! requests sent and not yet answered. A on a friend opens what can be done with them: Join the
//! room they host, Invite them to the game in play, Play Their Game, or Remove them, which asks
//! first. Joining and inviting are online link play, which today is a GBA game's on gpSP.

use std::collections::VecDeque;

use omega_friends::{Command, Friend, Game, Invite, News, Notice, Notices, PublicKey, Room};
use omega_input::{Action, Btn, Millis};
use omega_store::Platform;
use omega_ui::{Draw, Keyboard};

use crate::app::{App, Phase};
use crate::options::{OptionRow, OptionsView};
use crate::screens::keyboard::{type_key, Typed};
use crate::screens::lone::Lone;

/// How long a friend's toast stays up.
pub const NOTE_MS: Millis = 3_500;

/// The handheld's name when none was given.
pub const DEFAULT_NAME: &str = "proto-zero";

/// The default name before the project became Proto-Zero: a handheld that kept it is given the
/// new default, as a name the player never chose.
pub const OLD_DEFAULT_NAME: &str = "omega-zero";

/// The panel the friends list has up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FriendsPanel {
    List,
    /// What can be done with one friend.
    Friend(PublicKey),
}

/// The friends list while it is up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FriendsMenu {
    pub panel: FriendsPanel,
    pub row: OptionRow,
    /// The keyboard up for a friend code.
    pub typing: Option<Keyboard>,
    /// Asking whether to remove this friend.
    pub removing: Option<PublicKey>,
    /// What the last thing done came to, in the note until the cursor moves.
    pub said: Option<String>,
}

impl FriendsMenu {
    fn new() -> FriendsMenu {
        FriendsMenu {
            panel: FriendsPanel::List,
            row: OptionRow::FriendAdd,
            typing: None,
            removing: None,
            said: None,
        }
    }
}

/// What omega-zero last told the friends thread, so each is told again only when it changes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Told {
    network: Option<bool>,
    away: Option<bool>,
    settings: Option<omega_friends::Settings>,
    playing: Option<omega_friends::Playing>,
}

/// Friends' state in the app.
#[derive(Default)]
pub(crate) struct FriendsState {
    pub(crate) service: Option<omega_friends::Friends>,
    pub(crate) list: omega_friends::Snapshot,
    notices: Notices,
    told: Told,
    /// Toasts waiting their turn, and the one up and since when.
    notes: VecDeque<String>,
    pub(crate) note: Option<(String, Millis)>,
    pub(crate) note_face: Option<Lone>,
    pub(crate) menu: Option<FriendsMenu>,
    pub(crate) panel: Option<Lone>,
    pub(crate) question: Option<Lone>,
    /// Invites received, the newest last, with when they came.
    invites: Vec<(PublicKey, Invite, Millis)>,
    /// The room this handheld hosts for friends, while it does.
    pub(crate) room: Option<Room>,
    /// A friend's room to join once their game is in.
    join: Option<Room>,
    /// A friend's game to put in once the game in play is out.
    launch: Option<(String, Platform)>,
    /// A relay in memory friends are reached through instead of the public ones: two
    /// handhelds in a test, or desktops, finding each other.
    relay: Option<omega_friends::memory::MemoryRelay>,
}

/// The relays friends are reached through: RetroArch's netplay is not one of them.
fn connector(
    relay: Option<&omega_friends::memory::MemoryRelay>,
) -> Box<dyn omega_friends::relay::Connect> {
    if let Some(relay) = relay {
        return Box::new(relay.clone());
    }
    #[cfg(feature = "device")]
    {
        Box::new(omega_friends::relay::Tls::default())
    }
    // off the handheld the public relays are only reached when asked for, so the tests and a
    // desktop left running reach no one
    #[cfg(not(feature = "device"))]
    {
        match std::env::var("OMEGA_FRIENDS").as_deref() {
            Ok("live") => Box::new(omega_friends::relay::Tls::default()),
            _ => Box::new(omega_friends::memory::MemoryRelay::new()),
        }
    }
}

/// `platform` as friends name systems: its folder's name, in small letters.
pub fn system_key(platform: Platform) -> String {
    platform.dir_name().to_ascii_lowercase()
}

fn platform_of(system: &str) -> Option<Platform> {
    Platform::ALL
        .into_iter()
        .find(|p| p.dir_name().eq_ignore_ascii_case(system))
}

impl App {
    /// Friends started, where Settings › Friends has them on and the card is known.
    pub(crate) fn start_friends(&mut self) {
        if !self.state.friends || self.friends.service.is_some() {
            return;
        }
        let Some(root) = self.root.clone() else {
            return;
        };
        let relays = omega_friends::service::RELAYS
            .iter()
            .map(|r| (*r).to_string())
            .collect();
        match omega_friends::Friends::start(
            &root.join("Config").join("friends"),
            self.friends_settings(),
            relays,
            connector(self.friends.relay.as_ref()),
        ) {
            Ok(service) => {
                self.friends.service = Some(service);
                self.friends.told = Told::default();
            }
            Err(e) => crate::log!("friends: could not start: {e}"),
        }
    }

    /// Friends stopped: the list leaves the screen, and friends see this handheld go offline.
    pub(crate) fn stop_friends(&mut self) {
        self.friends.service = None;
        self.friends.list = omega_friends::Snapshot::default();
        self.friends.notices = Notices::new();
        self.friends.invites.clear();
    }

    /// Friends reached through `relay`, started again on it: handhelds sharing one find each
    /// other with no network.
    pub fn use_friends_relay(&mut self, relay: omega_friends::memory::MemoryRelay) {
        self.friends.relay = Some(relay);
        self.stop_friends();
        self.start_friends();
    }

    /// This handheld's friend code, while friends is on.
    pub fn friend_code(&self) -> Option<&str> {
        self.friends
            .service
            .as_ref()
            .map(omega_friends::Friends::code)
    }

    pub fn friend_list(&self) -> &omega_friends::Snapshot {
        &self.friends.list
    }

    /// The name friends and online rooms see: the one given, else the RetroAchievements
    /// user's, else omega-zero's own.
    pub fn online_name(&self) -> String {
        if !self.state.online_name.is_empty() && self.state.online_name != OLD_DEFAULT_NAME {
            return self.state.online_name.clone();
        }
        self.root
            .as_deref()
            .and_then(crate::achievements::Account::load)
            .map(|a| omega_store::online_name(&a.user))
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| DEFAULT_NAME.to_string())
    }

    fn friends_settings(&self) -> omega_friends::Settings {
        omega_friends::Settings {
            name: self.online_name(),
            show_online: self.state.friends_online,
            show_game: self.state.friends_game,
        }
    }

    /// The game in play, as friends are told of it.
    fn playing_now(&self) -> omega_friends::Playing {
        let game = match &self.phase {
            Phase::Playing { .. } | Phase::Polaroids { .. } => self.seated_cart().map(|c| Game {
                title: c.title.clone(),
                system: system_key(c.platform),
            }),
            _ => None,
        };
        omega_friends::Playing {
            room: self.friends.room.clone().filter(|_| game.is_some()),
            game,
        }
    }

    /// Unix time, as friends' presence is stamped.
    fn friends_now(&self) -> u64 {
        u64::try_from(self.utc_secs()).unwrap_or(0)
    }

    /// Each frame: the friends thread told what changed, what it said taken in, the toasts
    /// moved on, and a friend's game put in or room joined once it can be.
    pub(crate) fn tick_friends(&mut self, now: Millis) {
        self.follow_friend_launch();
        self.tell_friends(now);
        // after the news, so a toast it brings shows this frame
        self.step_friend_notes(now);
    }

    fn tell_friends(&mut self, now: Millis) {
        if self.friends.service.is_none() {
            return;
        }
        let network = self.online();
        let away = matches!(self.phase, Phase::Doze { .. }) || self.shutting_down();
        let settings = self.friends_settings();
        let playing = self.playing_now();
        let told = &mut self.friends.told;
        let mut commands = Vec::new();
        if told.network != Some(network) {
            told.network = Some(network);
            commands.push(Command::Network(network));
        }
        if told.away != Some(away) {
            told.away = Some(away);
            commands.push(Command::Away(away));
        }
        if told.settings.as_ref() != Some(&settings) {
            told.settings = Some(settings.clone());
            commands.push(Command::Settings(settings));
        }
        if told.playing.as_ref() != Some(&playing) {
            told.playing = Some(playing.clone());
            commands.push(Command::Playing(playing));
        }
        let news = match &self.friends.service {
            Some(service) => {
                for command in commands {
                    service.send(command);
                }
                service.news()
            }
            None => Vec::new(),
        };
        for item in news {
            self.friend_news(item, now);
        }
        self.join_friend_room();
    }

    fn friend_news(&mut self, news: News, now: Millis) {
        match news {
            News::Snapshot(list) => {
                let at = self.friends_now();
                let notices = self.friends.notices.see(&list.friends, at);
                self.friends.list = list;
                for notice in notices {
                    self.friend_note(match notice {
                        Notice::Online { name } => format!("{name} is online"),
                        Notice::Playing { name, game } => format!("{name}: {game}"),
                    });
                }
            }
            News::Added(result) => {
                let said = match result {
                    Ok(name) => format!("Asked {name} to be friends"),
                    Err(fail) => add_fail_text(fail).to_string(),
                };
                if let Some(menu) = &mut self.friends.menu {
                    menu.said = Some(said);
                }
            }
            News::Request { name } => self.friend_note(format!("{name} wants to be friends")),
            News::Accepted { name } => self.friend_note(format!("{name} is now a friend")),
            News::Invite { from, name, invite } => {
                self.friend_note(format!("{name} invites you: {}", invite.game.title));
                self.friends.invites.retain(|(k, ..)| *k != from);
                self.friends.invites.push((from, invite, now));
            }
        }
    }

    /// A toast for a friend, in turn after any before it, where Settings has them on.
    fn friend_note(&mut self, text: String) {
        if self.state.friend_toasts {
            self.friends.notes.push_back(text);
        }
    }

    fn step_friend_notes(&mut self, now: Millis) {
        let done = self
            .friends
            .note
            .as_ref()
            .is_none_or(|(_, since)| now.saturating_sub(*since) >= NOTE_MS);
        if done {
            self.friends.note = self.friends.notes.pop_front().map(|text| (text, now));
        }
    }

    /// The friend toast up now.
    pub fn friend_note_text(&self) -> Option<&str> {
        self.friends.note.as_ref().map(|(text, _)| text.as_str())
    }

    pub fn set_friend_note_face(&mut self, face: Lone) {
        self.friends.note_face = Some(face);
    }

    /// The friend toast in the bottom left corner, over everything but the bar.
    pub(crate) fn draw_friend_note(&self, out: &mut Vec<Draw>) {
        let (Some(_), Some(face)) = (&self.friends.note, self.friends.note_face) else {
            return;
        };
        let bar = match self.bar_place() {
            Some(_) => omega_ui::kit::action::TALL,
            None => 0,
        };
        let px = omega_ui::SPRITE_PX;
        let y = omega_gfx::out_h().saturating_sub((bar + face.h + 4) * px);
        out.push(omega_ui::kit::pixel::quad(
            face.tex,
            face.w,
            face.h,
            (4 * px) as f32,
            y as f32,
        ));
    }

    /// START and MENU together: the friends list up, or put away.
    pub(crate) fn toggle_friends(&mut self) {
        if self.friends.menu.take().is_some() {
            return;
        }
        let blocked = matches!(
            self.phase,
            Phase::SetClock { .. } | Phase::Doze { .. } | Phase::Network(_)
        ) || self.in_setup()
            || self.shutting_down()
            || self.pause_menu.is_some()
            || self.game_menu.is_some()
            || self.disc_screen.is_some();
        if blocked {
            return self.refuse();
        }
        self.friends.menu = Some(FriendsMenu::new());
    }

    pub fn friends_menu(&self) -> Option<&FriendsMenu> {
        self.friends.menu.as_ref()
    }

    /// The rows the panel up shows.
    fn friends_rows(&self) -> Vec<OptionRow> {
        let Some(menu) = &self.friends.menu else {
            return Vec::new();
        };
        match &menu.panel {
            FriendsPanel::List => {
                let list = &self.friends.list;
                let mut rows = vec![OptionRow::FriendAdd];
                rows.extend((0..list.requests.len()).map(|i| OptionRow::FriendRequest(i as u16)));
                rows.extend(self.friends_in_order().into_iter().map(OptionRow::Friend));
                rows.extend((0..list.asked.len()).map(|i| OptionRow::FriendAsked(i as u16)));
                rows
            }
            FriendsPanel::Friend(key) => {
                let Some(friend) = self.friend(key) else {
                    return vec![OptionRow::FriendRemove];
                };
                let mut rows = Vec::new();
                if self.friend_room(friend).is_some() {
                    rows.push(OptionRow::FriendJoin);
                }
                if self.may_invite() {
                    rows.push(OptionRow::FriendInvite);
                }
                if self.friend_cart(friend).is_some() {
                    rows.push(OptionRow::FriendPlay);
                }
                rows.push(OptionRow::FriendRemove);
                rows
            }
        }
    }

    /// The friends' places in the list, those online first and among them those playing.
    fn friends_in_order(&self) -> Vec<u16> {
        let now = self.friends_now();
        let mut order: Vec<(usize, &Friend)> =
            self.friends.list.friends.iter().enumerate().collect();
        order.sort_by_key(|(_, f)| (!f.online(now), f.game(now).is_none(), f.name.to_lowercase()));
        order.into_iter().map(|(i, _)| i as u16).collect()
    }

    fn friend(&self, key: &PublicKey) -> Option<&Friend> {
        self.friends.list.friends.iter().find(|f| f.key == *key)
    }

    /// The room `friend` hosts, or invited this handheld to, while it is likely still open.
    fn friend_room(&self, friend: &Friend) -> Option<(Game, Room)> {
        let now = self.friends_now();
        if let (Some(room), Some(game)) = (friend.room(now), friend.game(now)) {
            return Some((game.clone(), room.clone()));
        }
        let fresh = omega_friends::service::INVITE_SECS * 1000;
        self.friends
            .invites
            .iter()
            .rev()
            .find(|(k, _, at)| *k == friend.key && self.now().saturating_sub(*at) < fresh)
            .map(|(_, invite, _)| (invite.game.clone(), invite.room.clone()))
    }

    /// The cart on the shelf that is `friend`'s game, where it is not the one in play.
    fn friend_cart(&self, friend: &Friend) -> Option<&omega_store::Cart> {
        let game = friend.game(self.friends_now())?;
        self.cart_of(game)
            .filter(|c| self.seated_cart().is_none_or(|s| s.stem != c.stem))
    }

    fn cart_of(&self, game: &Game) -> Option<&omega_store::Cart> {
        let platform = platform_of(&game.system)?;
        self.carts()
            .find(|c| c.platform == platform && c.title == game.title)
    }

    /// A friend may be invited to the game in play: online link play, a GBA game's on gpSP.
    fn may_invite(&self) -> bool {
        matches!(self.phase, Phase::Playing { .. })
            && self.online_possible()
            && self.online()
            && !self.link_active()
    }

    /// What the panel up shows.
    pub fn friends_view(&self) -> Option<OptionsView> {
        let menu = self.friends.menu.as_ref()?;
        if menu.typing.is_some() {
            return None;
        }
        let rows = self.friends_rows();
        let lit = rows.iter().position(|r| *r == menu.row).unwrap_or(0);
        let first = lit
            .saturating_sub(crate::options::VIEW_ROWS - 1)
            .min(rows.len().saturating_sub(crate::options::VIEW_ROWS));
        let row = rows.get(lit).copied().unwrap_or(menu.row);
        Some(OptionsView {
            title: match menu.panel {
                FriendsPanel::List => "FRIENDS",
                FriendsPanel::Friend(_) => "FRIEND",
            },
            lines: rows
                .iter()
                .skip(first)
                .take(crate::options::VIEW_ROWS)
                .map(|r| (*r, self.friends_label(*r), self.friends_value(*r)))
                .collect(),
            lit: lit - first,
            above: first > 0,
            below: first + crate::options::VIEW_ROWS < rows.len(),
            qr: None,
            web: None,
            dim: Vec::new(),
            note: menu.said.clone().unwrap_or_else(|| self.friends_note(row)),
        })
    }

    /// The friend a row of the list stands for.
    fn friend_at(&self, row: OptionRow) -> Option<&Friend> {
        match row {
            OptionRow::Friend(i) => self.friends.list.friends.get(usize::from(i)),
            _ => match &self.friends.menu.as_ref()?.panel {
                FriendsPanel::Friend(key) => self.friend(key),
                FriendsPanel::List => None,
            },
        }
    }

    pub(crate) fn friends_label(&self, row: OptionRow) -> String {
        let list = &self.friends.list;
        match row {
            OptionRow::FriendRequest(i) => {
                list.requests.get(usize::from(i)).map(|p| p.name.clone())
            }
            OptionRow::FriendAsked(i) => list.asked.get(usize::from(i)).map(|p| p.name.clone()),
            OptionRow::Friend(_) => self.friend_at(row).map(|f| f.name.clone()),
            _ => None,
        }
        .unwrap_or_else(|| row.label().to_string())
    }

    pub(crate) fn friends_value(&self, row: OptionRow) -> String {
        let now = self.friends_now();
        match row {
            OptionRow::FriendRequest(_) => "REQUEST".to_string(),
            OptionRow::FriendAsked(_) => "ASKED".to_string(),
            OptionRow::Friend(_) => match self.friend_at(row) {
                Some(f) if self.invited_by(f) => "INVITES YOU".to_string(),
                Some(f) => match (f.online(now), f.game(now)) {
                    (true, Some(game)) => {
                        crate::screens::lone::fitted(&game.title.to_uppercase(), 120)
                    }
                    (true, None) => "ONLINE".to_string(),
                    (false, _) => "OFFLINE".to_string(),
                },
                None => String::new(),
            },
            _ => String::new(),
        }
    }

    fn invited_by(&self, friend: &Friend) -> bool {
        self.friends.invites.iter().any(|(k, ..)| *k == friend.key)
            && self.friend_room(friend).is_some()
    }

    fn friends_note(&self, row: OptionRow) -> String {
        let now = self.friends_now();
        match row {
            OptionRow::FriendAdd => match (self.friend_code(), self.friends.list.connected) {
                (None, _) => "Friends is off in Settings".to_string(),
                (Some(_), false) if !self.online() => {
                    "Join a Wi-Fi network to reach friends".to_string()
                }
                (Some(code), _) => format!("Your code: {code}"),
            },
            OptionRow::FriendRequest(_) => "A accepts, X declines".to_string(),
            OptionRow::FriendAsked(_) => "Waiting for them, X cancels".to_string(),
            OptionRow::Friend(_) => match self.friend_at(row) {
                Some(f) if self.invited_by(f) => self
                    .friend_room(f)
                    .map(|(game, _)| format!("Invites you to {}", game.title))
                    .unwrap_or_default(),
                Some(f) => match (f.online(now), f.game(now)) {
                    (true, Some(game)) => format!("Playing {}", game.title),
                    (true, None) => "Online".to_string(),
                    (false, _) => "Offline".to_string(),
                },
                None => String::new(),
            },
            OptionRow::FriendJoin => match self.friend_at(row).and_then(|f| self.friend_room(f)) {
                Some((game, _)) => format!("Their room for {}", game.title),
                None => String::new(),
            },
            OptionRow::FriendInvite => "Opens a room and asks them in".to_string(),
            OptionRow::FriendPlay => match self.friend_at(row).and_then(|f| f.game(now)) {
                Some(game) => format!("Puts {} in", game.title),
                None => String::new(),
            },
            row => row.note().to_string(),
        }
    }

    /// A press while the friends list is up: it has them all.
    pub(crate) fn friends_input(&mut self, action: Action) {
        let Some(menu) = &mut self.friends.menu else {
            return;
        };
        if let Some(keys) = &mut menu.typing {
            match type_key(keys, action) {
                Typed::Submit => {
                    let code = std::mem::take(&mut keys.text);
                    menu.typing = None;
                    self.add_friend(&code);
                }
                Typed::Cancel => menu.typing = None,
                Typed::Edited | Typed::Ignored => {}
            }
            return;
        }
        if let Some(key) = menu.removing {
            match action {
                Action::GbaDown(Btn::A) => {
                    if let Some(service) = &self.friends.service {
                        service.send(Command::Remove(key));
                    }
                    *menu = FriendsMenu::new();
                }
                Action::GbaDown(Btn::B) | Action::Friends => menu.removing = None,
                _ => {}
            }
            return;
        }
        let rows = self.friends_rows();
        let Some(menu) = &mut self.friends.menu else {
            return;
        };
        if !rows.contains(&menu.row) {
            menu.row = rows.first().copied().unwrap_or(OptionRow::FriendAdd);
        }
        let row = menu.row;
        let at = rows.iter().position(|r| *r == row).unwrap_or(0);
        match action {
            Action::GbaDown(Btn::Up) if !rows.is_empty() => {
                menu.row = rows[(at + rows.len() - 1) % rows.len()];
                menu.said = None;
            }
            Action::GbaDown(Btn::Down) if !rows.is_empty() => {
                menu.row = rows[(at + 1) % rows.len()];
                menu.said = None;
            }
            Action::GbaDown(Btn::B) | Action::QuickMenu => match menu.panel {
                FriendsPanel::Friend(_) => *menu = FriendsMenu::new(),
                FriendsPanel::List => self.friends.menu = None,
            },
            Action::Friends => self.friends.menu = None,
            Action::GbaDown(Btn::A) => self.friends_press(row),
            Action::GbaDown(Btn::X) => self.friends_cancel(row),
            _ => {}
        }
    }

    /// A friend code typed on Add Friend: the handheld with it looked for and asked.
    pub fn add_friend(&mut self, code: &str) {
        if let Some(menu) = &mut self.friends.menu {
            menu.said = Some("Looking for that code".to_string());
        }
        if let Some(service) = &self.friends.service {
            service.send(Command::Add(code.to_string()));
        }
    }

    fn friends_press(&mut self, row: OptionRow) {
        let list = self.friends.list.clone();
        match row {
            OptionRow::FriendAdd if self.friends.service.is_some() => {
                if let Some(menu) = &mut self.friends.menu {
                    menu.typing = Some(Keyboard::default());
                    menu.said = None;
                }
            }
            OptionRow::FriendRequest(i) => {
                if let (Some(p), Some(service)) =
                    (list.requests.get(usize::from(i)), &self.friends.service)
                {
                    service.send(Command::Accept(p.key));
                }
            }
            OptionRow::Friend(_) => {
                if let (Some(key), Some(menu)) =
                    (self.friend_at(row).map(|f| f.key), &mut self.friends.menu)
                {
                    menu.panel = FriendsPanel::Friend(key);
                    menu.said = None;
                    let first = self.friends_rows().first().copied();
                    if let (Some(first), Some(menu)) = (first, &mut self.friends.menu) {
                        menu.row = first;
                    }
                }
            }
            OptionRow::FriendRemove => {
                if let Some(key) = self.friend_at(row).map(|f| f.key) {
                    if let Some(menu) = &mut self.friends.menu {
                        menu.removing = Some(key);
                    }
                }
            }
            OptionRow::FriendJoin => {
                let room = self.friend_at(row).and_then(|f| self.friend_room(f));
                match room {
                    Some((game, room)) => self.join_friend(&game, room),
                    None => self.refuse(),
                }
            }
            OptionRow::FriendInvite => {
                let key = self.friend_at(row).map(|f| f.key);
                match key {
                    Some(key) => self.invite_friend(key),
                    None => self.refuse(),
                }
            }
            OptionRow::FriendPlay => {
                let cart = self
                    .friend_at(row)
                    .and_then(|f| self.friend_cart(f))
                    .map(|c| (c.stem.clone(), c.platform));
                match cart {
                    Some(cart) => self.play_friends_game(cart),
                    None => self.refuse(),
                }
            }
            _ => self.refuse(),
        }
    }

    /// X: a request received declined, or one sent taken back.
    fn friends_cancel(&mut self, row: OptionRow) {
        let list = &self.friends.list;
        let key = match row {
            OptionRow::FriendRequest(i) => list.requests.get(usize::from(i)).map(|p| (p.key, true)),
            OptionRow::FriendAsked(i) => list.asked.get(usize::from(i)).map(|p| (p.key, false)),
            _ => None,
        };
        match (key, &self.friends.service) {
            (Some((key, true)), Some(service)) => service.send(Command::Decline(key)),
            (Some((key, false)), Some(service)) => service.send(Command::Remove(key)),
            _ => self.refuse(),
        }
    }

    /// Invite: a room opened for the game in play, its password made up, and the friend asked
    /// in.
    fn invite_friend(&mut self, key: PublicKey) {
        let Some(cart) = self.seated_cart() else {
            return self.refuse();
        };
        let game = Game {
            title: cart.title.clone(),
            system: system_key(cart.platform),
        };
        if !self.host_for_friends() {
            return;
        }
        let Some(room) = self.friends.room.clone() else {
            return;
        };
        if let Some(service) = &self.friends.service {
            service.send(Command::Invite(key, Invite { game, room }));
        }
        self.friends.menu = None;
    }

    /// The link screen hosting online, with a room friends are given the way into. False, with
    /// the reason said, where the game in play cannot.
    fn host_for_friends(&mut self) -> bool {
        self.open_game_menu();
        if self.game_menu.is_none() {
            return false;
        }
        self.set_link_online(true);
        if !self.going_online() {
            self.close_game_menu();
            self.refuse();
            return false;
        }
        self.friends.room = Some(Room {
            nick: self.online_name(),
            password: Room::new_password(),
        });
        self.last_role = crate::app::LinkRow::Host;
        self.pick_netplay(crate::app::LinkRow::Host);
        true
    }

    /// The password a room hosted now takes: the friends' room's, while there is one.
    pub(crate) fn hosting_password(&self) -> String {
        match &self.friends.room {
            Some(room) => room.password.clone(),
            None => self.state.online_password.clone(),
        }
    }

    /// The friends' room closes with the link, or once the game is out.
    pub(crate) fn friends_room_closed(&mut self) {
        self.friends.room = None;
    }

    /// Join: the friend's game put in, if another is in play or none is, and their room joined
    /// once it is.
    fn join_friend(&mut self, game: &Game, room: Room) {
        let Some(cart) = self.cart_of(game).map(|c| (c.stem.clone(), c.platform)) else {
            if let Some(menu) = &mut self.friends.menu {
                menu.said = Some(format!("{} is not on this handheld", game.title));
            }
            return;
        };
        self.friends.join = Some(room);
        self.friends.menu = None;
        if self.seated().is_some_and(|stem| stem == cart.0)
            && matches!(self.phase, Phase::Playing { .. })
        {
            return;
        }
        self.play_friends_game(cart);
    }

    /// Play Their Game: the game in play taken out, and the friend's put in.
    fn play_friends_game(&mut self, cart: (String, Platform)) {
        self.friends.menu = None;
        self.friends.launch = Some(cart);
        match self.phase {
            Phase::Playing { .. } | Phase::Inserting { .. } => self.eject(),
            Phase::Shelf => self.follow_friend_launch(),
            _ => {}
        }
    }

    /// The friend's game put in, once the shelf is back.
    fn follow_friend_launch(&mut self) {
        if !matches!(self.phase, Phase::Shelf) || self.slide.is_some() {
            return;
        }
        let Some((stem, platform)) = self.friends.launch.take() else {
            return;
        };
        let Some((at, i)) = self.seat_of(&stem, Some(platform)) else {
            return;
        };
        self.shelf_at = at;
        self.shelf_mut().select(i);
        self.insert(!self.state.auto_load);
    }

    /// A friend's room joined once their game is in and on screen: the link screen online,
    /// the rooms listed, and theirs joined with its password as soon as it is found.
    fn join_friend_room(&mut self) {
        if self.friends.join.is_none()
            || !matches!(self.phase, Phase::Playing { .. })
            || self.screen < 1.0
            || self.game_menu.is_some()
        {
            return;
        }
        let Some(room) = self.friends.join.take() else {
            return;
        };
        self.open_game_menu();
        if self.game_menu.is_none() {
            return;
        }
        self.set_link_online(true);
        if !self.going_online() {
            return self.close_game_menu();
        }
        self.friends_joining = Some(room);
        self.list_rooms();
    }

    /// The friend's room among the rooms listed, joined with its password; none listed by
    /// their name leaves the list up to pick from.
    pub(crate) fn join_listed_friend_room(&mut self) {
        let Some(wanted) = self.friends_joining.take() else {
            return;
        };
        let found = self
            .online_rooms
            .iter()
            .find(|r| r.username == wanted.nick)
            .cloned();
        if let Some(room) = found {
            self.join_password = wanted.password;
            self.join_room(room);
        }
    }

    /// Settings › Friends switched on or off.
    pub(crate) fn switch_friends(&mut self) {
        match self.state.friends {
            true => self.start_friends(),
            false => self.stop_friends(),
        }
    }

    pub fn set_friends_panel(&mut self, panel: Lone) {
        self.friends.panel = Some(panel);
    }

    pub fn set_friends_question(&mut self, panel: Lone) {
        self.friends.question = Some(panel);
    }

    /// The question up over the list: whether to remove a friend, by their name.
    pub fn friends_question(&self) -> Option<String> {
        let key = self.friends.menu.as_ref()?.removing?;
        let name = self.friend(&key).map_or("them", |f| f.name.as_str());
        Some(format!("Remove {name}?"))
    }

    /// The list over the screen, dimmed behind it, or its keyboard, or its question.
    pub(crate) fn draw_friends(&self, out: &mut Vec<Draw>) {
        let Some(menu) = &self.friends.menu else {
            return;
        };
        crate::screens::question::dim_behind(out);
        if let Some(t) = self.typing() {
            return self.draw_keyboard(&t, out);
        }
        if let Some(panel) = &self.friends.panel {
            panel.draw(out);
        }
        if menu.removing.is_some() {
            crate::screens::question::dim_behind(out);
            if let Some(panel) = &self.friends.question {
                panel.draw(out);
            }
        }
    }

    /// The keyboard the friends list has up, for a friend code.
    pub(crate) fn friends_typing(&self) -> Option<crate::list_view::TypingView<'_>> {
        let keys = self.friends.menu.as_ref()?.typing.as_ref()?;
        Some(crate::list_view::TypingView {
            prompt: "A friend's code, as K7Q2M-9XDA4".to_string(),
            keys,
            refused: false,
        })
    }
}

fn add_fail_text(fail: omega_friends::AddFail) -> &'static str {
    use omega_friends::AddFail;
    match fail {
        AddFail::BadCode => "A code is 10 letters and digits",
        AddFail::NotFound => "No one has that code",
        AddFail::Yourself => "That code is your own",
        AddFail::Already => "Already friends",
        AddFail::Offline => "Join a Wi-Fi network to add friends",
    }
}
