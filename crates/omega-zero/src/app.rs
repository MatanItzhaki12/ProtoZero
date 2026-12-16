use std::collections::HashMap;
use std::path::{Path, PathBuf};

use omega_gfx::{out_h, out_w};
use omega_input::{Action, Btn, Keys, MUTE_CHORD_MS};
use omega_power::{Battery, Charge, LedState, LidPolicy, Power};
use omega_retro::LinkChannel;
use omega_store::{
    format_stamp, read_app_state, scan, AppState, BackdropStyle, Cart, Core, Platform, StateEntry,
    StateRing, Theme, BLUE_LIGHT_MAX, BRIGHTNESS_MAX, VOLUME_MAX,
};
use omega_ui::kit::action::Font;
use omega_ui::kit::fade::stepped;
use omega_ui::{
    backdrop_shift, board_from, board_zoom, draw_backdrop, draw_pattern, draw_solid, ease, grown,
    lid_of, lift_of, model_box, model_cart_at, on_board, posed_cart, posed_face, push_cart_side,
    sockets_of, CartDive, CartMeshes, CartModel, ChromeColours, ClockPicker, CornerBadge, Draw,
    FfState, GaugeIcon, GbShell, Hud, HudKind, KeyboardFaces, LinkBadge, LinkFaces, Links, Millis,
    Placed, Polaroids, PowerChoice, Refusal, SettingsFaces, SettingsRow, Shelf, Sockets, TexId,
    Toast, GBA_SOCKETS, HOP_LIFT, LID_SHADOW_H, LID_SHADOW_W, SHADOW_AT, SHADOW_H, SPRITE_PX,
    TOP_BAR_H, TURN_PAD,
};

use crate::audio::Sfx;
use crate::background_screen::{Backdrop, BackgroundScreen};
use crate::bluetooth::bluetooth_jobs;
use crate::bluetooth_screen::{Bluetooth, BluetoothScreen};
use crate::boot_fade::BootFade;
use crate::core_picker::{Chip, CorePicker, Outcome, Press};
use crate::disc_screen::{DiscBar, DiscScreen};
use crate::favorites::{favorite_carts, read_favorites, read_recents, ShelfKind};
use crate::label_screen::{Labels, LabelsScreen};
use crate::label_sync::{label_jobs, Account, LabelJobs, NoKey, Want};
use crate::link_kind::{link_carried, link_kind, serial_option, LinkKind};
use crate::link_radio::{radio_jobs, LinkRole, RadioJob, RadioJobs};
use crate::link_screen::{LinkBar, LinkSprites};
use crate::link_start::{link_port, LinkFail, LinkProgress, LinkStarter, LinkStep};
use crate::nav::{even, offsets, Dir, End, Offsets, Slide, SLIDE_MS};
use crate::opening::Opening;
use crate::options::OptionsScreen;
use crate::pause_menu::{PauseMenu, PendingUndo};
use crate::persist::{self, Snapshot};
use crate::screens::bar::BarFaces;
use crate::screens::clock::clock_screen;
use crate::screens::info::InfoScreen;
use crate::screens::keyboard::typing_of;
use crate::screens::lone::Lone;
use crate::screens::power::{PowerScreen, PowerSlide};
use crate::ssh::{ssh_server, Ssh};
use crate::start_notice::StartNotice;
use crate::video_mode::{self, VideoMode};
use crate::wifi::{wifi_jobs, WifiJobs};
use crate::wifi_screen::{Summary, Watch, Wifi, WifiScreen};

mod core_picker;
mod disc;
mod draw;
mod input;
mod link;
mod net;
mod picture;
mod power;
mod saves;
mod shelf;
mod sound;

pub use sound::Output;
use sound::{BtVolume, Jack};

pub const INSERT_S: f32 = 0.88;
const INSERT_HOLD_S: f32 = 0.28;

pub const SEATED_AT: f32 = INSERT_S - INSERT_HOLD_S;

pub const EJECT_S: f32 = SEATED_AT;

/// How far into its way in a UMD waits while its disc spins up: at the top of its rise.
const LOADING_HOLD: f32 = 0.2;

/// How a UMD's disc spins in its window as its game loads: up from still the way a drive spins
/// one up, slowly off the mark, then faster and faster, to `DISC_SPIN` turns a second, near
/// enough by `DISC_SPIN_UP` seconds. A disc that fast is a blur to the eye, and is drawn as one.
/// The UMD is held up at the top of its rise until it has spun at full speed for a moment,
/// `DISC_SPUN` seconds from the press, and its game opens only once it is all the way in and
/// the screen is dark, so the core's opening never stalls a frame of the spin.
const DISC_SPIN: f32 = 20.0;
const DISC_SPIN_UP: f32 = 1.6;
const DISC_SPUN: f32 = DISC_SPIN_UP + 0.4;

const EJECT_HOLD_S: f32 = 0.2;

const POWER_ON_S: f32 = 0.6;

const POWER_OFF_S: f32 = 0.5;

const VOLUME_STEP: u8 = 5;

const AUTOSAVE_MS: Millis = 60_000;
const AUTOSAVE_PSP_MS: Millis = 300_000;

const BATTERY_CRITICAL: u8 = 5;

const BATTERY_POLL_MS: Millis = 10_000;

const CHARGE_POLL_MS: Millis = 1_000;

const BATTERY_LOW: u8 = 20;

pub const LINK_LOST_MS: Millis = 2000;

const PLAY_HOLD_MS: Millis = 500;

/// How long the screen after the power menu's choice is drawn before omega-zero may restart or
/// power off: its slide in, and a few frames at rest, so the frame left on the panel while the
/// platform takes the handheld down is the still one.
const SHUTDOWN_SHOW_MS: Millis = SLIDE_MS + 120;

/// How long the shelf's pill takes to rise into place with a new system or letter.
const PILL_IN_MS: Millis = 220;
/// How long a letter jumped to stays in the pill before the system comes back.
const LETTER_SHOWN_MS: Millis = 2200;
/// How far under the resting lid's bottom edge the middle of its shadow falls.
const LID_SHADOW_DROP: f32 = 29.0;
const FACES_WAIT_MS: Millis = 1500;

const ALERT_HOLD: f32 = 0.45;
const ALERT_GONE: f32 = 0.9;

const CLOCK_FLOOR: i64 = 1_577_836_800;

struct LinkSession {
    client_id: u16,
    lost_at: Option<Millis>,
}

struct LinkStarting {
    starter: LinkStarter,
    client_id: u16,
}

struct Reload {
    stem: String,
    role: LinkRow,
    cancelled: bool,
    from: LinkKind,
    from_serial: &'static str,
    fallback: bool,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum GameMenu {
    Pick(LinkRow),
    /// The rooms open online, the lit one's place in the list.
    Rooms {
        lit: usize,
    },
    Working {
        role: LinkRow,
        step: LinkStep,
        since: Millis,
    },
    Linked {
        role: LinkRow,
        worked: Millis,
        since: Millis,
        opened: bool,
    },
    Failed {
        role: LinkRow,
        fail: LinkFail,
        worked: Millis,
        since: Millis,
    },
    Unplug {
        role: LinkRow,
        since: Millis,
    },
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum LinkRow {
    Host,
    Join,
}

impl LinkRow {
    pub const ALL: [LinkRow; 2] = [LinkRow::Host, LinkRow::Join];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn text(self) -> &'static str {
        match self {
            LinkRow::Host => "Host",
            LinkRow::Join => "Join",
        }
    }

    pub fn role(self) -> LinkRole {
        match self {
            LinkRow::Host => LinkRole::Host,
            LinkRow::Join => LinkRole::Join,
        }
    }

    pub fn client_id(self) -> u16 {
        match self {
            LinkRow::Host => 0,
            LinkRow::Join => 1,
        }
    }

    pub fn other(self) -> LinkRow {
        match self {
            LinkRow::Host => LinkRow::Join,
            LinkRow::Join => LinkRow::Host,
        }
    }

    pub fn from_client_id(id: u16) -> LinkRow {
        if id == 0 {
            LinkRow::Host
        } else {
            LinkRow::Join
        }
    }
}

pub const LINKED_HOLD_MS: Millis = 1000;

pub const UNPLUG_HOLD_MS: Millis = 420;

#[derive(Clone, Debug)]
pub enum Phase {
    SetClock {
        picker: ClockPicker,
        seed: i64,
        from_menu: bool,
    },
    Shelf,
    /// The settings START opens on the shelf, with `row` lit.
    Settings {
        row: SettingsRow,
    },
    /// What the buttons do, on the shelf and in a game, opened with a SELECT tap on the shelf.
    Controls,
    Inserting {
        cart: String,
        t: f32,
        core_ready: bool,
        resumed: bool,
        clean: bool,
    },
    Playing {
        cart: String,
    },
    Ejecting {
        cart: String,
        t: f32,
    },
    Polaroids {
        cart: String,
    },
    About,
    Network(WifiScreen),
    /// Bluetooth and its devices, opened from Settings.
    Bluetooth(BluetoothScreen),
    /// The panel Y opened on one of Network's rows: Wi-Fi, network time or SSH.
    Info(InfoScreen),
    Labels(LabelsScreen),
    Background(BackgroundScreen),
    /// The GAMEPLAY or SHELF panel, opened from Settings.
    Options(OptionsScreen),
    Doze {
        cart: Option<String>,
    },
}

/// What the bar across the top prints beside its icons: the time, the battery's figure, and the
/// bolt shown while the handheld charges, baked in its ink. The save-state switcher shows the
/// same bar.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Readouts {
    pub clock: omega_ui::Printed,
    pub percent: omega_ui::Printed,
    pub bolt: Option<TexId>,
}

pub struct App {
    pub(crate) phase: Phase,
    /// FAVORITES first, then each system's shelf, in `Platform::ALL`'s order. A shelf with
    /// nothing on it is passed over.
    pub(crate) shelves: Vec<(ShelfKind, Shelf)>,
    /// The carts starred with Y, as Config/favorites.txt lists them.
    pub(crate) favorites: Vec<(Platform, String)>,
    /// The menu a tap of MENU opens over a game, as on Slot.
    pub(crate) pause_menu: Option<PauseMenu>,
    /// The MENU panel, once baked.
    pub(crate) pause_panel: Option<Lone>,
    /// Game Hint, while the in-game menu has it open.
    pub(crate) hint: crate::hint_menu::HintState,
    /// The card, repaired should the kernel turn it read-only.
    pub(crate) card: crate::card_repair::CardRepair,
    /// The save or load the menu's Undo can take back, and when it was made.
    pub(crate) pending_undo: Option<(PendingUndo, Millis)>,
    pub(crate) shelf_at: usize,
    pub(crate) play_held: Option<Millis>,
    pub(crate) refusal: Option<Refusal>,
    pub(crate) refused_from: Option<f32>,
    pub(crate) alert_face: Option<TexId>,
    /// The disc of the UMD going in, by its game's stem, uploaded to spin in its window while
    /// the game loads.
    spin_disc: Option<(String, TexId, TexId, TexId)>,
    /// How long the UMD going in has spun, in seconds, and how far it has turned, in radians.
    pub(crate) spin: (f32, f32),
    /// What holding POWER has put over the screen: its menu, or the screen after its choice.
    pub(crate) power_screen: Option<PowerScreen>,
    /// The slide to or from a power screen under way.
    pub(crate) power_slide: Option<PowerSlide>,
    /// The POWER menu's panel, and the one shown after its choice, once baked.
    pub(crate) power_menu_panel: Option<Lone>,
    pub(crate) going_panel: Option<Lone>,
    pub(crate) core_picker: Option<CorePicker>,
    /// The cart editor SELECT+START opened over the shelf, while it is open or closing.
    pub(crate) cart_editor: Option<crate::cart_editor::CartEditor>,
    /// Its panel, once baked.
    pub(crate) cart_editor_panel: Option<Lone>,
    pub(crate) core_board_face: Option<TexId>,
    pub(crate) core_lid_face: Option<TexId>,
    pub(crate) core_faces_stem: Option<String>,
    pub(crate) core_socket_faces: Vec<TexId>,
    pub(crate) core_chip_faces: Vec<TexId>,
    pub(crate) core_blank_chip_face: Option<TexId>,
    pub(crate) core_chip_shadow_face: Option<TexId>,
    /// The blank chip and its shadow for each board whose sockets are not the GBA's.
    pub(crate) core_chip_faces_for: Vec<(Sockets, TexId, TexId)>,
    pub(crate) core_lid_shadow_face: Option<TexId>,
    pub(crate) game_menu: Option<GameMenu>,
    /// The DISC screen SELECT + MENU opens over a PlayStation game on several discs.
    pub(crate) disc_screen: Option<DiscScreen>,
    /// The game a disc was swapped into the drive of, and that disc, counting from 0.
    pub(crate) disc_in: Option<(String, usize)>,
    /// A disc swapped in that the core has yet to be handed.
    pub(crate) disc_swap: Option<usize>,
    /// The DISC screen's panel, and its bar.
    pub(crate) disc_panel: Option<Lone>,
    pub(crate) disc_bar: Option<DiscBar>,
    pub(crate) link_sprites: Option<LinkSprites>,
    pub(crate) link_hardware: LinkKind,
    pub(crate) last_role: LinkRow,
    pub(crate) link_choices: HashMap<String, LinkKind>,
    pub(crate) link_loaded: Option<&'static str>,
    pub(crate) link_reload: Option<(String, &'static str)>,
    reload: Option<Reload>,
    /// The link screen's LINK panel, and its bar.
    pub(crate) link_panel: Option<Lone>,
    pub(crate) link_bar: Option<LinkBar>,
    starting: Option<LinkStarting>,
    pub(crate) link_transport: Option<(u16, Box<dyn LinkChannel>)>,
    /// The other player's name, when an online link gave one.
    pub(crate) link_peer: Option<String>,
    /// The link screen goes online rather than nearby, for a game that can.
    pub(crate) link_online: bool,
    /// The rooms open online, as the lobby last listed them, and their listing under way.
    pub(crate) online_rooms: Vec<crate::netplay_lobby::Room>,
    pub(crate) rooms_fetch: Option<crate::link_start::RoomsFetch>,
    pub(crate) rooms_failed: bool,
    /// The room picked to join.
    pub(crate) online_room: Option<crate::netplay_lobby::Room>,
    /// The LINK panel's row under the cursor, and the keyboard up over it for NAME or PASSWORD.
    pub(crate) link_field: crate::link_screen::LinkField,
    pub(crate) link_typing: Option<(crate::link_screen::LinkField, omega_ui::Keyboard)>,
    /// Save Backup's thread, what its panels are doing, and whether a network was joined at
    /// the last frame, for a pass once one is.
    pub(crate) save_backup: Option<crate::save_backup::SaveBackup>,
    pub(crate) backup_ui: crate::backup_settings::BackupUi,
    /// What the SAVES panels show.
    pub(crate) saves_ui: crate::saves_settings::SavesUi,
    /// The room on the card, measured on a thread from boot on.
    pub(crate) card_room: crate::saves_settings::CardRoom,
    pub(crate) backup_joined: bool,
    /// The passes that copied and failed, as last toasted, and whether a failure was told of
    /// since the last copy: a failure is told once, until saves copy again.
    pub(crate) backup_seen: (u64, u64),
    pub(crate) backup_fail_told: bool,
    /// When Save Backup last asked Wi-Fi to join again, for saves waiting on a network.
    pub(crate) backup_woke_at: Option<Millis>,
    /// The stick a game's menu set, for the session's pad to take.
    pub(crate) stick_pending: Option<crate::input::Stick>,
    /// How the DS game in play's screens show, whether it has layouts of its own for Fulldex,
    /// and a change of how they show or a swap of its screens the game's menu or SELECT+Y made,
    /// for the session to hand the emulator.
    pub(crate) ds_arrangement: omega_ds::Arrangement,
    pub(crate) ds_has_fulldex: bool,
    pub(crate) ds_arrangement_pending: Option<omega_ds::Arrangement>,
    pub(crate) ds_swap_pending: bool,
    /// The keyboard asks again for a room's password, the one given having been turned away.
    pub(crate) link_refused: bool,
    /// Local, the link goes to RetroArch on this network rather than to another handheld.
    pub(crate) link_retroarch: bool,
    /// Local, the link goes to a Switch nearby: the handheld hosts a Switch Local room.
    pub(crate) link_switch: bool,
    /// The LINK panel shows its ADVANCED rows.
    pub(crate) link_advanced: bool,
    /// The room being joined, kept to ask for its password again, and the password given.
    pub(crate) pending_join: Option<crate::netplay_lobby::Room>,
    pub(crate) join_password: String,
    pub(crate) restarting: bool,
    pub(crate) act_at: Millis,
    pub(crate) root: Option<PathBuf>,
    pub(crate) state: AppState,
    pub(crate) vol_before: Vec<(u8, bool, Millis)>,
    /// Bluetooth headphones' own volume, kept as the console's.
    pub(crate) bt_volume: BtVolume,
    /// Bluetooth headphones connected without their sound, since when, and when they were last
    /// asked to connect it.
    pub(crate) bt_audio_wait: Option<(String, Millis, Option<Millis>)>,
    /// How many times the headphones connected now were asked to connect their sound.
    pub(crate) bt_audio_asks: u8,
    /// Headphones connected whose own volume is being set before sound goes to them, and since
    /// when.
    pub(crate) bt_volume_wait: Option<(String, Millis)>,
    /// Where the sound played as last followed.
    pub(crate) output: Output,
    /// When the sound, held silent as it left headphones, may play again.
    pub(crate) hush_until: Option<Millis>,
    /// The check for an update as Wi-Fi first joins a network: since when it has been joined,
    /// whether the check was made, and whether an update found was told of.
    pub(crate) update_online_since: Option<Millis>,
    pub(crate) update_checked: bool,
    pub(crate) update_told: bool,
    pub(crate) snapshot: Option<Box<dyn Snapshot>>,
    pub(crate) core: Core,
    pub(crate) colour_pending: Option<bool>,
    pub(crate) link_player: Option<u8>,
    pub(crate) platform: Platform,
    pub(crate) named_core: bool,
    pub(crate) video_mode: VideoMode,
    link: Option<LinkSession>,
    pub(crate) sfx: Option<Sfx>,
    /// The shelf and the cart picked as the menus' sounds last saw them, for the tick as the
    /// pick moves.
    pub(crate) sound_pick: Option<(usize, usize)>,
    pub(crate) polaroids: Option<Polaroids>,
    /// The switcher asking whether to delete the save it shows, that question's panel, and the
    /// X DELETE line between RETURN and LOAD.
    pub(crate) delete_asked: bool,
    pub(crate) delete_panel: Option<Lone>,
    /// The shelf asking whether to take the picked game's star off, and its panel.
    pub(crate) unfavorite_asked: bool,
    pub(crate) unfavorite_panel: Option<Lone>,
    pub(crate) delete_hint: Option<Lone>,
    pub(crate) clock_panel: Option<Lone>,
    pub(crate) settings_faces: Option<SettingsFaces>,
    pub(crate) about_modal: Option<Lone>,
    pub(crate) wallpaper: Option<TexId>,
    /// The top bar's clock, figure and bolt, baked in its ink.
    pub(crate) top_readouts: Readouts,
    pub(crate) shelf_platform: omega_ui::Printed,
    pub(crate) name_pending: bool,
    /// A game's start took omega-zero down last time: the boot leaves it on the shelf, or the
    /// seated cart where that game is not there, rather than resume either.
    hold_resume: bool,
    /// The letter jumped to with Up or Down, shown in the pill for a while in place of the
    /// system.
    pub(crate) pill_letter: Option<char>,
    /// When the pill rose with what it shows now.
    pub(crate) shelf_named: Option<Millis>,
    pub(crate) hud: Hud,
    pub(crate) screen: f32,
    pub(crate) game_ready: bool,
    pub(crate) clock: f64,
    pub(crate) power: Option<Power>,
    pub(crate) dozed_at: Millis,
    pub(crate) woke_on_press: bool,
    pub(crate) autosave_at: Millis,
    pub(crate) pending_save: Option<std::thread::JoinHandle<()>>,
    /// The game whose save that is.
    pending_for: Option<(Platform, String)>,
    pub(crate) battery_at: Millis,
    pub(crate) charge_at: Millis,
    /// The headphone jack, and whether its last read disagreed with what is believed of it.
    pub(crate) jack: Jack,
    pub(crate) jack_doubt: bool,
    pub(crate) headphones_at: Millis,
    pub(crate) battery: Option<Battery>,
    pub(crate) last_led: Option<LedState>,
    pub(crate) powering_off: bool,
    pub(crate) radio: Box<dyn RadioJobs>,
    pub(crate) wifi: Wifi,
    pub(crate) ssh: Ssh,
    pub(crate) network_faces: Option<omega_ui::network::NetworkFaces>,
    pub(crate) info_faces: Option<omega_ui::network::InfoFaces>,
    pub(crate) controls_panel: Option<Lone>,
    pub(crate) keyboard_faces: Option<KeyboardFaces>,
    pub(crate) link_faces: Option<LinkFaces>,
    pub(crate) bluetooth: Bluetooth,
    /// The channel to the headphones connected, AirPods or Galaxy Buds, for their noise
    /// control and battery.
    pub(crate) phones: crate::headphones::Keeper,
    /// The Bluetooth modal's faces, laid out as Network's.
    pub(crate) bluetooth_faces: Option<omega_ui::network::NetworkFaces>,
    pub(crate) labels: Labels,
    pub(crate) labels_panel: Option<Lone>,
    /// Carts whose labels arrived and whose faces are still drawn without them.
    pub(crate) stale_faces: Vec<(Platform, String)>,
    pub(crate) background_panel: Option<Lone>,
    /// The pattern the shelf is drawn over, the width of its picture, and what it was drawn
    /// as, so a stale one is not shown while the new one is made.
    pub(crate) backdrop_face: Option<(TexId, u32, BackdropStyle, u8)>,
    /// The move between screens under way, while it slides.
    pub(crate) slide: Option<Slide>,
    /// The card's Config/theme.txt, which the shelf's chrome is drawn in when there is one.
    pub(crate) theme: Option<Theme>,
    /// The bar along the bottom: its actions and the hints between them.
    pub(crate) bar_faces: Option<BarFaces>,
    /// The boot logo over the shelf while it fades out at boot.
    pub(crate) boot_fade: Option<BootFade>,
    /// The opening over the shelf while it plays at boot.
    pub(crate) opening: Option<Opening>,
    /// The notice that the last start of a game took omega-zero down, from the boot that found
    /// it noted until it is put away.
    pub(crate) start_notice: Option<StartNotice>,
    /// The games put in last, the latest first, as Config/recents.txt lists them.
    pub(crate) recents: Vec<(Platform, String)>,
    /// How long each game has been played, and the seconds of the one in the slot not yet
    /// counted into it.
    pub(crate) play_log: crate::play_log::PlayLog,
    pub(crate) play_secs: f32,
    /// The GAMEPLAY or SHELF panel, once baked.
    /// Each options panel as last baked, by its title.
    pub(crate) options_panels: Vec<(&'static str, Lone)>,
    /// Each system's games switched off its default core by hand, as EMULATORS last counted.
    pub(crate) switched: Vec<(Platform, Vec<String>)>,
    /// Settings' Update: omega-zero fetching its latest release.
    pub(crate) updater: crate::update::Updater,
    /// Frame blending or the Game Boy's palette changed, for the game in play to take.
    pub(crate) core_options_pending: bool,
    /// The picked cart's name over the shelf, baked, with its size in art pixels.
    pub(crate) title_face: Option<(TexId, u32, u32)>,
    /// Where signing in to RetroAchievements stands.
    pub(crate) cheevos: crate::achievements::Cheevos,
    /// The friends list: the service, what it last said, its menu and its toasts.
    pub(crate) friends: crate::friends::FriendsState,
    /// A friend's room being looked for in the lobby, to join once it is listed.
    pub(crate) friends_joining: Option<omega_friends::Room>,
    /// START went down on the shelf with nothing else since: its release opens the core picker.
    pub(crate) shelf_start: bool,
    /// First boot's lookup of the network's time, and when it started.
    pub(crate) setup_time: Option<(crate::net_time::Lookup, Millis)>,
    /// The setup's steps beyond the panel showing: the setup's page among them.
    pub(crate) setup: crate::setup::SetupState,
}

fn shelves_of(carts: Vec<Cart>, favorites: &[(Platform, String)]) -> Vec<(ShelfKind, Shelf)> {
    let starred = favorite_carts(&carts, favorites);
    let mut rows: Vec<(Platform, Vec<Cart>)> =
        Platform::ALL.iter().map(|p| (*p, Vec::new())).collect();
    for cart in carts {
        if let Some((_, row)) = rows.iter_mut().find(|(p, _)| *p == cart.platform) {
            row.push(cart);
        }
    }
    [
        (ShelfKind::Recents, Shelf::new(Vec::new())),
        (ShelfKind::Favorites, Shelf::new(starred)),
    ]
    .into_iter()
    .chain(
        rows.into_iter()
            .map(|(platform, carts)| (ShelfKind::System(platform), Shelf::new(carts))),
    )
    .collect()
}

impl App {
    pub fn new(carts: Vec<Cart>) -> Self {
        App::with_favorites(carts, Vec::new())
    }

    /// The shelves of `carts`, the ones of them in `favorites` on FAVORITES too.
    pub fn with_favorites(carts: Vec<Cart>, favorites: Vec<(Platform, String)>) -> Self {
        let shelves = shelves_of(carts, &favorites);
        let shelf_at = shelves
            .iter()
            .position(|(_, s)| !s.carts.is_empty())
            .unwrap_or(0);
        App {
            radio: radio_jobs(),
            wifi: Wifi::new(wifi_jobs()),
            ssh: Ssh::new(ssh_server()),
            network_faces: None,
            info_faces: None,
            controls_panel: None,
            keyboard_faces: None,
            link_faces: None,
            bluetooth: Bluetooth::new(bluetooth_jobs()),
            phones: Default::default(),
            bluetooth_faces: None,
            labels: Labels::new(Box::new(NoKey::default()), None),
            labels_panel: None,
            stale_faces: Vec::new(),
            background_panel: None,
            backdrop_face: None,
            slide: None,
            theme: None,
            bar_faces: None,
            boot_fade: None,
            opening: None,
            start_notice: None,
            recents: Vec::new(),
            play_log: crate::play_log::PlayLog::default(),
            play_secs: 0.0,
            options_panels: Vec::new(),
            switched: Vec::new(),
            updater: Default::default(),
            core_options_pending: false,
            title_face: None,
            cheevos: Default::default(),
            friends: Default::default(),
            friends_joining: None,
            shelf_start: false,
            setup_time: None,
            setup: Default::default(),
            phase: Phase::Shelf,
            shelves,
            favorites,
            pause_menu: None,
            pause_panel: None,
            hint: crate::hint_menu::HintState::default(),
            card: crate::card_repair::CardRepair::default(),
            pending_undo: None,
            shelf_at,
            play_held: None,
            refusal: None,
            refused_from: None,
            alert_face: None,
            spin_disc: None,
            spin: (0.0, 0.0),
            power_screen: None,
            power_slide: None,
            power_menu_panel: None,
            going_panel: None,
            core_picker: None,
            cart_editor: None,
            cart_editor_panel: None,
            core_board_face: None,
            core_lid_face: None,
            core_faces_stem: None,
            core_socket_faces: Vec::new(),
            core_chip_faces: Vec::new(),
            core_blank_chip_face: None,
            core_chip_shadow_face: None,
            core_chip_faces_for: Vec::new(),
            core_lid_shadow_face: None,
            game_menu: None,
            disc_screen: None,
            disc_in: None,
            disc_swap: None,
            disc_panel: None,
            disc_bar: None,
            link_sprites: None,
            link_hardware: LinkKind::Cable,
            last_role: LinkRow::Host,
            link_choices: HashMap::new(),
            link_loaded: None,
            link_reload: None,
            reload: None,
            link_panel: None,
            link_bar: None,
            starting: None,
            link_transport: None,
            link_peer: None,
            link_online: false,
            online_rooms: Vec::new(),
            rooms_fetch: None,
            rooms_failed: false,
            online_room: None,
            link_field: crate::link_screen::LinkField::Role,
            link_typing: None,
            save_backup: None,
            backup_ui: Default::default(),
            saves_ui: Default::default(),
            card_room: Default::default(),
            backup_joined: false,
            backup_seen: (0, 0),
            backup_fail_told: false,
            backup_woke_at: None,
            stick_pending: None,
            ds_arrangement: omega_ds::Arrangement::default(),
            ds_has_fulldex: false,
            ds_arrangement_pending: None,
            ds_swap_pending: false,
            link_refused: false,
            link_retroarch: false,
            link_switch: false,
            link_advanced: false,
            pending_join: None,
            join_password: String::new(),
            restarting: false,
            act_at: 0,
            root: None,
            state: AppState::default(),
            vol_before: Vec::new(),
            bt_volume: BtVolume::default(),
            bt_audio_wait: None,
            bt_audio_asks: 0,
            bt_volume_wait: None,
            output: Output::Speaker,
            hush_until: None,
            update_online_since: None,
            update_checked: false,
            update_told: false,
            snapshot: None,
            core: Core::default(),
            colour_pending: None,
            link_player: None,
            platform: Platform::default(),
            named_core: false,
            video_mode: VideoMode::default(),
            link: None,
            sfx: None,
            sound_pick: None,
            polaroids: None,
            delete_asked: false,
            delete_panel: None,
            unfavorite_asked: false,
            unfavorite_panel: None,
            delete_hint: None,
            clock_panel: None,
            settings_faces: None,
            about_modal: None,
            wallpaper: None,
            top_readouts: Readouts::default(),
            shelf_platform: omega_ui::Printed::default(),
            name_pending: false,
            hold_resume: false,
            pill_letter: None,
            shelf_named: None,
            hud: Hud::new(),
            screen: 0.0,
            game_ready: false,
            clock: 0.0,
            power: None,
            dozed_at: 0,
            woke_on_press: false,
            autosave_at: AUTOSAVE_MS,
            pending_save: None,
            pending_for: None,
            battery_at: BATTERY_POLL_MS,
            charge_at: CHARGE_POLL_MS,
            jack: Jack::default(),
            jack_doubt: false,
            headphones_at: 0,
            battery: None,
            last_led: None,
            powering_off: false,
        }
    }

    pub fn boot(root: &Path) -> Self {
        crate::root::ensure(root);
        omega_ui::set_theme(Theme::read(root));
        let mut app = App::with_favorites(scan(root).unwrap_or_default(), read_favorites(root));
        app.root = Some(root.to_path_buf());
        app.theme = Theme::read_override(root);
        app.state = read_app_state(root);
        crate::update::adopt_name(root);
        crate::time_zone::follow(app.state.utc_offset_min);
        app.show_holo();
        app.wifi.start(app.state.wifi);
        app.ssh.start(app.state.ssh, Some(root));
        app.bluetooth.start(app.state.bluetooth);
        app.labels = Labels::new(label_jobs(root), Account::load(root));
        app.start_achievements();
        app.start_friends();
        app.start_save_backup();
        app.warm_saves(root);
        app.recents = read_recents(root);
        app.play_log = crate::play_log::PlayLog::read(root);
        app.sort_shelves();
        app.refresh_recents();
        app.refresh_marks();
        // RECENTS, when shown, is the shelf a boot comes up on, as on Slot
        if app.state.show_recents && !app.shelves[0].1.carts.is_empty() {
            app.shelf_at = 0;
        }
        if let Some(fell) = persist::take_starting(root) {
            crate::log!("{fell} took omega-zero down as it started; it is not resumed");
            app.hold_resume = true;
            app.start_notice = StartNotice::of(root, &fell);
        }
        if app.state.clock_set {
            app.start();
        } else {
            app.begin_setup();
        }
        app
    }

    pub(crate) fn start(&mut self) {
        // the game whose start took omega-zero down is the one left on the shelf; a notice
        // naming a game not on the shelf would be wrong to say it was left there
        let fell = self
            .start_notice_names()
            .and_then(|f| self.seat_of(&f.stem, Some(f.platform)));
        if fell.is_none() {
            self.start_notice = None;
        }
        let seated = if fell.is_some() {
            fell
        } else if self.single_cart() {
            Some((self.shelf_at, 0))
        } else {
            let stem = self.state.cart.clone();
            let platform = self.state.cart_platform;
            stem.and_then(|stem| self.seat_of(&stem, platform))
        };
        self.phase = Phase::Shelf;
        let held = std::mem::take(&mut self.hold_resume);
        match seated {
            Some((at, i)) if held => {
                self.shelf_at = at;
                self.shelf_mut().select(i);
                self.state.cart = None;
                self.state.cart_platform = None;
                self.name_pending = true;
            }
            Some((at, i)) => {
                self.shelf_at = at;
                self.shelf_mut().select(i);
                self.insert(false);
                if let Phase::Inserting { resumed, t, .. } = &mut self.phase {
                    *resumed = true;
                    *t = INSERT_S;
                }
            }
            None => {
                self.state.cart = None;
                self.state.cart_platform = None;
                self.name_pending = true;
                self.pick_last();
            }
        }
    }

    pub fn root(&self) -> Option<&Path> {
        self.root.as_deref()
    }

    pub fn wall_secs(&self) -> i64 {
        self.utc_secs() + i64::from(self.state.utc_offset_min) * 60
    }

    pub(crate) fn utc_secs(&self) -> i64 {
        self.power
            .as_ref()
            .map_or_else(system_secs, omega_power::Power::now)
    }

    pub fn set_cart_shadow(&mut self, face: TexId) {
        for (_, shelf) in &mut self.shelves {
            shelf.set_shadow(face);
        }
    }

    pub fn set_cart_meshes(&mut self, meshes: CartMeshes) {
        for (_, shelf) in &mut self.shelves {
            shelf.set_meshes(meshes);
        }
    }

    /// The black outline that backs a `model` cart not drawn as a model, on every shelf.
    pub fn set_model_shadow(&mut self, model: CartModel, face: TexId) {
        for (_, shelf) in &mut self.shelves {
            shelf.set_model_shadow(model, face);
        }
    }

    /// `model`'s holo sheen, on every shelf: its frames, the light from one end of the label to
    /// the other.
    pub fn set_model_holo(&mut self, model: CartModel, frames: Vec<TexId>) {
        for (_, shelf) in &mut self.shelves {
            shelf.set_model_holo(model, frames.clone());
        }
    }

    /// Has every shelf show the holo sheen, or none, as Labels > Holo Sheen says.
    pub(crate) fn show_holo(&mut self) {
        for (_, shelf) in &mut self.shelves {
            shelf.set_holo_shown(self.state.holo);
        }
    }

    pub fn set_gb_cart_shadows(&mut self, notched: TexId, rounded: TexId) {
        for (_, shelf) in &mut self.shelves {
            shelf.set_gb_shadow(GbShell::Notched, notched);
            shelf.set_gb_shadow(GbShell::Rounded, rounded);
        }
    }

    pub fn set_wallpaper(&mut self, face: TexId) {
        self.wallpaper = Some(face);
    }

    pub fn set_link_faces(&mut self, faces: LinkFaces) {
        self.link_faces = Some(faces);
    }

    /// What the bar across the top shows the handheld connected to: Bluetooth while it is on
    /// (none on a handheld without it), and SSH, with SFTP, while it is switched on and a
    /// network is joined.
    pub fn links(&self) -> Links {
        let joined = self.wifi.status().joined();
        Links {
            wifi: joined,
            bluetooth: self.bluetooth.present().then(|| self.bluetooth.enabled()),
            ssh: joined && self.state.ssh && self.ssh.present(),
        }
    }

    /// The top bar's clock, figure and bolt, baked in `chrome_colours().ink`.
    pub fn set_top_readouts(&mut self, readouts: Readouts) {
        self.top_readouts = readouts;
    }

    /// Moves to the screen `to`, the one shown now sliding away as it comes in.
    pub fn go(&mut self, to: Phase, dir: Dir) {
        let from = std::mem::replace(&mut self.phase, to);
        self.slide_from(from, dir);
    }

    /// Slides from `from` to the phase there is now, when a screen changed in place into
    /// another, as the Network screen does putting its keyboard up.
    pub(crate) fn slide_from(&mut self, from: Phase, dir: Dir) {
        self.slide = Some(Slide {
            from,
            dir,
            started: self.now(),
        });
    }

    /// Ends the slide under way, if there is one, as though its time were up: between two
    /// screens, or to or from a power screen.
    pub fn finish_slide(&mut self) {
        self.slide = None;
        self.power_slide = None;
    }

    /// The move between screens under way.
    pub fn slide(&self) -> Option<&Slide> {
        self.slide.as_ref()
    }

    pub fn phase(&self) -> &Phase {
        &self.phase
    }

    /// Every cart on the card, once: FAVORITES holds only carts its systems' shelves do.
    pub fn carts(&self) -> impl Iterator<Item = &Cart> {
        self.system_shelves()
            .flat_map(|(_, shelf)| shelf.carts.iter())
    }

    pub fn seated_cart(&self) -> Option<&Cart> {
        let stem = match &self.phase {
            Phase::Inserting { cart, .. }
            | Phase::Playing { cart }
            | Phase::Ejecting { cart, .. }
            | Phase::Polaroids { cart } => cart,
            Phase::Doze { cart: Some(cart) } => cart,
            _ => return None,
        };
        self.shelf().carts.iter().find(|c| c.stem == *stem)
    }

    pub fn single_cart(&self) -> bool {
        self.carts().count() == 1
    }

    /// Sets each cart's face, in `carts()`'s order; FAVORITES draws its carts on the same ones.
    pub fn set_faces(&mut self, faces: Vec<TexId>) {
        let mut faces = faces.into_iter();
        for (kind, shelf) in &mut self.shelves {
            if *kind == ShelfKind::Favorites {
                continue;
            }
            let n = shelf.carts.len();
            shelf.set_faces(faces.by_ref().take(n).collect());
        }
        self.share_favorite_faces();
    }

    pub fn set_snapshot(&mut self, snapshot: Box<dyn Snapshot>) {
        self.snapshot = Some(snapshot);
    }

    pub fn set_core(&mut self, core: Core) {
        self.core = core;
    }

    pub fn set_platform(&mut self, platform: Platform) {
        self.platform = platform;
    }

    pub fn set_named_core(&mut self, named: bool) {
        self.named_core = named;
    }

    /// The system of the cart in the handheld, or of the last one there.
    pub fn platform(&self) -> Platform {
        self.platform
    }

    pub fn set_link_loaded(&mut self, serial: &'static str) {
        self.link_loaded = Some(serial);
    }

    pub fn link_mode(&self, stem: &str) -> (LinkKind, &'static str) {
        let Some((cart, auto)) = self.auto_link(stem) else {
            return (LinkKind::Cable, "auto");
        };
        let chosen = self.link_choices.get(stem).copied().unwrap_or(auto);
        (chosen, serial_option(chosen, auto, &cart.code, &cart.title))
    }

    pub fn link_active(&self) -> bool {
        self.link.is_some()
    }

    pub fn begin_link(&mut self, client_id: u16) {
        self.link = Some(LinkSession {
            client_id,
            lost_at: None,
        });
        self.sync_link_badge();
    }

    pub fn link_client_id(&self) -> Option<u16> {
        self.link.as_ref().map(|s| s.client_id)
    }

    pub fn may_rewind(&self) -> bool {
        !self.link_active() && !self.hardcore()
    }

    /// No state loads while linked, nor in RetroAchievements' hardcore.
    pub fn may_load_state(&self) -> bool {
        !self.link_active() && !self.hardcore()
    }

    pub fn may_fast_forward(&self) -> bool {
        !self.link_active() && self.state.ff_speed != 0 && self.platform.fast_forwards()
    }

    /// Whether held X and Y are turbo A and B, as Settings > Gameplay has it.
    pub fn turbo_on(&self) -> bool {
        self.state.turbo
    }

    /// Whether a game shows the frame after the one it is at, as Settings > Gameplay has it.
    pub fn run_ahead_on(&self) -> bool {
        self.state.run_ahead
    }

    /// The options frame blending and the Game Boy's palette set on the game in play: blending
    /// on the GBA's and the Game Boys' cores, the palette on an original Game Boy game on mGBA.
    pub fn core_extras(&self) -> Vec<(&'static str, &'static str)> {
        let mut set = Vec::new();
        if matches!(self.platform, Platform::Gba | Platform::Gb | Platform::Gbc) {
            set.extend(self.state.blending.option(self.core));
        }
        if self.platform == Platform::Gb && self.core == Core::Mgba {
            match self.state.gb_colors {
                omega_store::GbColors::Auto => set.extend([
                    ("mgba_gb_colors_preset", "1"),
                    ("mgba_gb_colors", "GBC Dark Green →A"),
                ]),
                omega_store::GbColors::Palette(p) => set.extend([
                    ("mgba_gb_colors_preset", "0"),
                    ("mgba_gb_colors", p.core_name()),
                ]),
            }
        }
        set
    }

    pub(crate) fn queue_core_options(&mut self) {
        self.core_options_pending = true;
    }

    /// Whether `core_extras` changed since the game in play last took them.
    pub fn take_core_options(&mut self) -> bool {
        std::mem::take(&mut self.core_options_pending)
    }

    pub fn end_link(&mut self) {
        self.link = None;
        self.link_player = None;
        self.link_peer = None;
        self.online_room = None;
        self.friends_room_closed();
        self.sync_link_badge();
        self.radio.ask(RadioJob::Down);
        self.radio.ask(RadioJob::Cool);
    }

    pub fn peer_lost(&mut self) {
        if matches!(self.game_menu, Some(GameMenu::Linked { .. })) {
            self.game_menu = None;
        }
        let now = self.now();
        if let Some(session) = &mut self.link {
            session.lost_at.get_or_insert(now);
        }
        self.sync_link_badge();
    }

    pub fn bios_mismatch(&mut self) {
        if !self.link_active() {
            return;
        }
        let role = self
            .link_client_id()
            .map_or(self.last_role, LinkRow::from_client_id);
        self.end_link();
        self.hud.toast(Toast::BiosMismatch, self.now());
        self.unplug(role);
    }

    pub fn peer_ended(&mut self) {
        if !self.link_active() {
            return;
        }
        let role = self
            .link_client_id()
            .map_or(self.last_role, LinkRow::from_client_id);
        self.end_link();
        self.hud.toast(Toast::PeerEnded, self.now());
        self.unplug(role);
    }

    pub fn link_badge(&self) -> LinkBadge {
        self.hud.link()
    }

    fn sync_link_badge(&mut self) {
        let badge = match &self.link {
            None => LinkBadge::Off,
            Some(s) => match (s.client_id == 0, s.lost_at.is_some()) {
                (true, false) => LinkBadge::Hosting,
                (false, false) => LinkBadge::Joined,
                (true, true) => LinkBadge::HostingLost,
                (false, true) => LinkBadge::JoinedLost,
            },
        };
        self.hud.set_link(badge);
    }

    pub fn take_sfx(&mut self) -> Option<Sfx> {
        self.sfx.take()
    }

    pub fn set_rumble(&mut self, strength: u16) {
        if let Some(power) = &mut self.power {
            power.set_rumble(strength);
        }
    }

    pub fn rumble_enabled(&self) -> bool {
        self.state.rumble
    }

    pub fn ff_speed(&self) -> u8 {
        self.state.ff_speed
    }

    pub fn ff_sound(&self) -> bool {
        self.state.ff_sound
    }

    /// The clock reads 24-hour time, else 12-hour.
    pub fn clock_24h(&self) -> bool {
        self.state.clock_24h
    }

    /// Whether a screen over the game holds it paused: the link screen, the DISC screen, the
    /// pause menu or the friends list.
    pub fn game_menu_open(&self) -> bool {
        self.game_menu.is_some()
            || self.disc_screen.is_some()
            || self.pause_menu.is_some()
            || self.friends_menu().is_some()
    }

    pub fn game_menu(&self) -> Option<GameMenu> {
        self.game_menu
    }

    pub fn take_link_transport(&mut self) -> Option<(u16, Box<dyn LinkChannel>)> {
        self.link_transport.take()
    }

    pub fn take_link_reload(&mut self) -> Option<(String, &'static str)> {
        self.link_reload.take()
    }

    pub fn link_player(&self) -> Option<u8> {
        self.link_player
    }

    pub fn core(&self) -> Core {
        self.core
    }

    pub fn link_reload_done(&mut self) {
        let Some(reload) = self.reload.take() else {
            return;
        };
        if reload.fallback {
            self.link_choices.insert(reload.stem, reload.from);
            self.close_game_menu();
            return self.refuse();
        }
        if reload.cancelled {
            return self.close_game_menu();
        }
        let since = match self.game_menu {
            Some(GameMenu::Working { since, .. }) => since,
            _ => self.now(),
        };
        let starter = self.link_starter(reload.role);
        self.start_link_from(starter, reload.role.client_id(), since);
    }

    pub fn link_reload_failed(&mut self) {
        let Some(mut reload) = self.reload.take() else {
            return;
        };
        if !reload.fallback {
            self.link_reload = Some((reload.stem.clone(), reload.from_serial));
            reload.fallback = true;
            self.reload = Some(reload);
            return;
        }
        self.link_choices.insert(reload.stem, reload.from);
        self.refuse_seated();
    }

    pub fn show_rewind(&mut self, fill: u8) {
        let now = self.now();
        self.hud.show(HudKind::Rewind, fill, false, now);
    }

    pub fn hide_rewind(&mut self) {
        self.hud.release_rewind();
    }

    /// Fast forward as `ff`, its badge saying the speed Settings sets.
    pub fn set_ff(&mut self, ff: FfState) {
        self.hud.set_ff(ff, self.state.ff_speed);
    }

    pub fn ff_badge(&self) -> Option<CornerBadge> {
        self.hud.ff_badge()
    }

    pub fn blue_light(&self) -> u8 {
        self.state.blue_light
    }

    pub fn brightness(&self) -> u8 {
        self.state.brightness
    }

    pub fn hud_icon(&self) -> GaugeIcon {
        self.hud.glyph()
    }

    pub fn now(&self) -> Millis {
        self.clock as Millis
    }

    pub fn update(&mut self, dt: f32) {
        self.clock += dt as f64 * 1000.0;
        self.count_play(dt);
        self.step_boot_fade(dt);
        self.step_opening(dt);
        self.step_start_notice(dt);
        // a letter jumped to shows in the pill for a while, then the system comes back
        if self.pill_letter.is_some()
            && self
                .shelf_named
                .is_some_and(|at| self.now().saturating_sub(at) > LETTER_SHOWN_MS)
        {
            self.pill_letter = None;
            self.shelf_platform = omega_ui::Printed::default();
            self.name_pending = true;
        }
        // the pill rises with the shelf's system once the shelf can be seen
        if self.name_pending
            && self.shelf_platform.face.is_some()
            && !self.opening_covers()
            && !self.start_notice_hides_shelf()
        {
            self.name_pending = false;
            self.shelf_named = Some(self.now());
        }
        self.timers();
        self.poll_link();
        self.poll_rooms();
        self.poll_backup();
        let now = self.now();
        let ready = self.core_faces_ready();
        if let Some(picker) = &mut self.core_picker {
            if picker.waiting() && (ready || picker.waited(now) >= FACES_WAIT_MS) {
                picker.start(now);
            }
        }
        if self.core_picker.is_some_and(|p| p.finished(now)) {
            self.core_picker = None;
        }
        self.tick_cart_editor(now);
        if !self.on_shelf() {
            self.shelf_mut().release_hold();
        }
        self.tick_shelf_sound();
        // the shelf keeps swaying while it slides away or back
        if self.shelf_shown() {
            let picking = self.core_picker.is_some() || self.cart_editor.is_some();
            let shelf = self.shelf_mut();
            shelf.tick(now);
            shelf.hold_still(picking);
            shelf.update(dt);
        }
        if self.slide.as_ref().is_some_and(|s| s.over(now)) {
            self.slide = None;
        }
        if self.power_slide.is_some_and(|s| s.over(now)) {
            self.power_slide = None;
        }
        self.step_spin(dt);
        let mut touched = false;
        // a UMD whose disc is spinning in its window waits up for its game
        let spinning = match &self.phase {
            Phase::Inserting { cart, .. } => self
                .spin_disc
                .as_ref()
                .is_some_and(|(stem, ..)| stem == cart),
            _ => false,
        };
        let spun = self.spin.0 >= DISC_SPUN;
        let next = match &mut self.phase {
            Phase::Inserting {
                cart,
                t,
                core_ready,
                resumed,
                ..
            } => {
                let was = *t;
                *t += dt;
                // a UMD is held up at the top of its rise while its disc spins up, and goes
                // in once it has spun at full speed a moment; its game opens behind the dark
                let hold = SEATED_AT * LOADING_HOLD;
                if spinning && !spun && !*resumed && was <= hold {
                    *t = t.min(hold);
                }
                let at = SEATED_AT - Sfx::Insert.lead();
                touched = !*resumed && was < at && *t >= at;
                (*t >= INSERT_S && *core_ready).then(|| Phase::Playing {
                    cart: std::mem::take(cart),
                })
            }
            Phase::Ejecting { t, .. } => {
                if self.screen <= 0.0 {
                    let was = *t;
                    *t += dt;
                    touched = was < 0.0 && *t >= 0.0;
                }
                (*t >= EJECT_S).then_some(Phase::Shelf)
            }
            _ => None,
        };
        if touched {
            self.sfx = Some(match self.phase {
                Phase::Ejecting { .. } => Sfx::Eject,
                _ => Sfx::Insert,
            });
        }
        if let Some(phase) = next {
            self.phase = phase;
            self.refused_from = None;
            let seated = match &self.phase {
                Phase::Playing { cart } => Some(cart.clone()),
                _ => None,
            };
            if seated.is_none() {
                self.link_loaded = None;
            }
            self.record_cart(seated);
        }
        self.step_screen(dt);
    }

    fn step_screen(&mut self, dt: f32) {
        let lit = matches!(self.phase, Phase::Playing { .. } | Phase::Polaroids { .. });
        let step = if lit {
            dt / POWER_ON_S
        } else {
            -dt / POWER_OFF_S
        };
        self.screen = (self.screen + step).clamp(0.0, 1.0);
    }

    pub fn screen_power(&self) -> f32 {
        self.screen
    }

    pub fn set_game_ready(&mut self, ready: bool) {
        self.game_ready = ready;
    }

    pub fn game_visible(&self) -> bool {
        self.game_ready && self.screen > 0.0
    }

    pub fn tick_ms(&mut self, now: Millis) {
        self.clock = self.clock.max(now as f64);
        self.timers();
    }

    fn timers(&mut self) {
        self.tick_achievements();
        let (now, watch) = (self.now(), self.wifi_watch());
        self.wifi.tick(now, watch);
        self.tick_setup(now);
        self.tick_friends(now);
        self.tick_hint();
        self.tick_card(now);
        self.bluetooth.tick(now, self.bluetooth_watch());
        let audio = self.bluetooth.connected_audio();
        crate::audio::bt_volume::watch(audio.as_deref());
        let ready = self.bluetooth_volume_ready(audio.as_deref(), now);
        crate::audio::route_bluetooth(audio.as_deref().filter(|_| ready));
        self.connect_bluetooth_sound(audio.as_deref(), now);
        self.follow_bluetooth_volume(now);
        self.read_jack(now);
        self.follow_output(now);
        self.end_hush(now);
        self.tell_headphones_noise();
        self.check_for_update(now);
        let phones = self.bluetooth.connected_headphones();
        self.phones.keep(
            phones.as_ref().map(|(mac, kind)| (mac.as_str(), *kind)),
            now,
        );
        self.tell_low_headphones();
        self.leave_gone_headphones();
        self.ssh.tick(now, self.state.ssh);
        self.labels.tick();
        self.take_labels();
        self.play_hold();
        if self.doze_expired() {
            self.on_doze_timeout();
        }
        if self.now() >= self.autosave_at {
            self.autosave();
        }
        if self.now() >= self.battery_at {
            self.battery_at = self.now() + BATTERY_POLL_MS;
            self.battery = self.power.as_ref().and_then(omega_power::Power::battery);
            if let Some(b) = self.battery {
                self.on_battery(b);
            }
        }
        if self.now() >= self.charge_at {
            self.charge_at = self.now() + CHARGE_POLL_MS;
            if let (Some(power), Some(b)) = (self.power.as_ref(), self.battery.as_mut()) {
                b.charge = power.charge();
            }
            let state = self.led_state();
            self.set_led(state);
        }
        if let Some(GameMenu::Linked {
            since,
            opened: false,
            ..
        }) = self.game_menu
        {
            if self.now().saturating_sub(since) >= LINKED_HOLD_MS {
                self.game_menu = None;
            }
        }
        if let Some(GameMenu::Unplug { since, .. }) = self.game_menu {
            if self.now().saturating_sub(since) >= UNPLUG_HOLD_MS {
                self.game_menu = None;
            }
        }
        if let Some(at) = self.link.as_ref().and_then(|s| s.lost_at) {
            if self.now().saturating_sub(at) >= LINK_LOST_MS {
                self.end_link();
            }
        }
    }

    pub fn led_state(&self) -> LedState {
        let Some(b) = self.battery else {
            return LedState::Running;
        };
        match b.charge {
            Charge::Charging => LedState::Charging,
            Charge::Full => LedState::Charged,
            _ if b.percent <= BATTERY_LOW => LedState::Low,
            _ => LedState::Running,
        }
    }

    fn set_led(&mut self, state: LedState) {
        if self.shutting_down() && state != LedState::Off {
            return;
        }
        if self.last_led == Some(state) {
            return;
        }
        self.last_led = Some(state);
        if let Some(power) = self.power.as_mut() {
            power.set_led(state);
        }
    }

    fn record_cart(&mut self, cart: Option<String>) {
        let platform = self.seated_cart().map(|c| c.platform);
        if self.state.cart == cart && self.state.cart_platform == platform {
            return;
        }
        // the game that was in the slot is done with: its time goes on the card
        self.write_play_log();
        self.state.cart = cart;
        self.state.cart_platform = platform;
        self.persist();
    }

    /// Counts `dt` seconds of the game on screen into its time played: only while it plays, not
    /// while its menu or the save states are up over it.
    fn count_play(&mut self, dt: f32) {
        if !matches!(self.phase, Phase::Playing { .. }) || self.pause_menu.is_some() {
            return;
        }
        self.play_secs += dt;
        if self.play_secs >= 1.0 {
            let whole = self.play_secs.floor();
            self.play_secs -= whole;
            if let Some(cart) = self.seated_cart() {
                let (platform, stem) = (cart.platform, cart.stem.clone());
                let now = u64::try_from(self.utc_secs()).unwrap_or(0);
                self.play_log.add(platform, &stem, whole as u64, now);
            }
        }
    }

    /// Writes the time played to the card, where any was played since it last was.
    pub(crate) fn write_play_log(&mut self) {
        if let Some(root) = &self.root {
            self.play_log.write(root);
        }
    }

    /// How long `stem` has been played, and when last.
    pub fn played(&self, platform: Platform, stem: &str) -> Option<crate::play_log::Played> {
        self.play_log.of(platform, stem)
    }

    pub(crate) fn persist(&self) {
        let Some(root) = &self.root else {
            return;
        };
        let text = omega_store::app_state_text(&self.state);
        if let Err(e) = crate::card_writer::write(&omega_store::state_path(root), text.into_bytes())
        {
            crate::log!("omega-zero.state: {e}");
        }
    }

    pub fn on_core_ready(&mut self) {
        let Phase::Inserting {
            cart, core_ready, ..
        } = &mut self.phase
        else {
            return;
        };
        *core_ready = true;
        let cart = cart.clone();
        self.retire_refused_resume(&cart);
    }

    fn retire_refused_resume(&mut self, stem: &str) {
        let Some(snapshot) = &self.snapshot else {
            return;
        };
        if snapshot.resume_trusted() {
            return;
        }
        if !self.named_core {
            return;
        }
        let Some(root) = &self.root else {
            return;
        };
        if let Some(h) = self.pending_save.take() {
            let _ = h.join();
        }
        let ring = StateRing::new(root, self.platform, self.core, stem);
        match ring.retire_resume(&format_stamp(self.wall_secs())) {
            Ok(moved) => {
                if let Some(to) = moved {
                    crate::log!(
                        "resume: {} refused this state, moved it to {}",
                        self.core.as_str(),
                        to.display()
                    );
                }
                // the refused state is kept aside, so this session's own resume and states
                // no longer overwrite anything the player could want back
                if let Some(snapshot) = &self.snapshot {
                    snapshot.trust_resume();
                }
            }
            Err(e) => crate::log!("resume: could not move the refused state aside: {e}"),
        }
    }

    pub fn on_core_failed(&mut self) {
        let caught = self.seat();
        let Phase::Inserting { cart, .. } = &mut self.phase else {
            return;
        };
        let cart = std::mem::take(cart);
        self.refuse_out(cart, caught);
    }

    fn refuse_out(&mut self, cart: String, caught: f32) {
        let t = (1.0 - caught) * EJECT_S;
        self.phase = Phase::Ejecting { cart, t };
        self.refused_from = Some(t);
    }

    pub fn refuse(&mut self) {
        self.refusal = Some(Refusal::started(self.now()));
    }

    pub fn refusal_active(&self, now: Millis) -> bool {
        self.refusal.is_some_and(|r| r.active(now))
    }

    pub fn seat(&self) -> f32 {
        match &self.phase {
            Phase::Shelf => 0.0,
            Phase::Inserting { t, resumed, .. } => {
                if *resumed {
                    1.0
                } else {
                    (t / SEATED_AT).clamp(0.0, 1.0)
                }
            }
            Phase::Ejecting { t, .. } => 1.0 - (t / EJECT_S).clamp(0.0, 1.0),
            _ => 1.0,
        }
    }

    /// The cart `stem` on its way into the handheld or out of it, the screen behind it `dim`.
    fn dive(&self, stem: &str, dim: f32, out: &mut Vec<Draw>) {
        let Some((cart, face)) = self.shelf().find(stem) else {
            return;
        };
        let alpha = self.alert_alpha();
        let (rest, scale) = self.shelf().selected_at();
        CartDive {
            cart,
            face,
            mesh: self.shelf().mesh_for(stem),
            stack: self.shelf().stack_for(stem),
            rest,
            scale,
            pose: self.shelf().pose(),
            seat: self.seat(),
            alert: self.alert_face.filter(|_| alpha > 0.0).map(|t| (t, alpha)),
            dim,
            screen: self.screen,
            game: self.game_ready,
            disc: self.spinning_disc(stem),
        }
        .draw(out);
    }

    /// Whether the core may be opened for the game going in. A UMD's waits until the UMD is
    /// all the way in and the screen dark, so the core's opening, the heaviest work the
    /// handheld does, never lands on the spin or the UMD's way in: the game starts a little
    /// later, and the animation is clean.
    pub fn core_may_open(&self) -> bool {
        !self.umd_going_in() || self.seat() >= 1.0
    }

    pub fn alert_visible(&self) -> bool {
        self.alert_alpha() > 0.0
    }

    /// How much of the refused cart's alert shows: all of it until the cart is `ALERT_HOLD` of
    /// the way out, then fading in the kit's four steps until it is gone at `ALERT_GONE`.
    pub fn alert_alpha(&self) -> f32 {
        let (Some(from), Phase::Ejecting { t, .. }) = (self.refused_from, &self.phase) else {
            return 0.0;
        };
        let span = EJECT_S - from;
        if span <= 0.0 {
            return 0.0;
        }
        let u = ((t - from) / span).clamp(0.0, 1.0);
        stepped((ALERT_GONE - u) / (ALERT_GONE - ALERT_HOLD))
    }

    pub fn set_alert_face(&mut self, face: TexId) {
        self.alert_face = Some(face);
    }

    fn auto_link(&self, stem: &str) -> Option<(&Cart, LinkKind)> {
        let cart = self.shelf().carts.iter().find(|c| c.stem == stem)?;
        let auto = link_kind(
            &cart.code,
            &cart.title,
            omega_store::header_clean(&cart.rom),
        );
        Some((cart, auto))
    }

    fn on_shelf(&self) -> bool {
        matches!(self.phase, Phase::Shelf)
    }

    /// The shelf is on the screen: shown, or sliding away or back.
    fn shelf_shown(&self) -> bool {
        self.on_shelf()
            || self
                .slide
                .as_ref()
                .is_some_and(|s| matches!(s.from, Phase::Shelf))
    }

    pub(crate) fn insert(&mut self, clean: bool) {
        // no game starts under the start notice
        if !self.on_shelf() || self.start_notice_shown() {
            return;
        }
        let Some(picked) = self.shelf().carts.get(self.shelf().index).cloned() else {
            return;
        };
        let cart = picked.stem.clone();
        self.note_recent(&picked);
        self.auto_back_up(&picked);
        self.play_held = None;
        self.refusal = None;
        self.refused_from = None;
        // a game goes in with its first disc in the drive
        self.disc_in = None;
        self.disc_swap = None;
        self.phase = Phase::Inserting {
            cart,
            t: 0.0,
            core_ready: false,
            resumed: false,
            clean,
        };
    }

    /// Backs the save of `picked`, going in, up by itself, where Saves › Auto Backup is on: on a
    /// thread of its own, as the cart's way in is drawn, and only where it changed since.
    fn auto_back_up(&self, picked: &Cart) {
        let keep = usize::from(self.state.auto_backups);
        let (true, Some(root)) = (keep > 0, self.root.clone()) else {
            return;
        };
        let game = crate::save_manager::Game::of(picked);
        let stamp = omega_store::format_stamp(self.wall_secs());
        let spawned = std::thread::Builder::new()
            .name("omega-auto-backup".into())
            .spawn(move || {
                crate::spawn::stand_back();
                if let Err(e) = crate::save_manager::auto_back_up(&root, &game, &stamp, keep) {
                    crate::log!("saves: auto backup of {}: {e}", game.stem);
                }
            });
        if let Err(e) = spawned {
            crate::log!("saves: no thread for the auto backup: {e}");
        }
    }

    pub fn starting_clean(&self) -> bool {
        matches!(self.phase, Phase::Inserting { clean: true, .. })
    }

    fn play_hold(&mut self) {
        let Some(at) = self.play_held else {
            return;
        };
        if !self.on_shelf() {
            self.play_held = None;
            return;
        }
        if self.now().saturating_sub(at) >= PLAY_HOLD_MS {
            self.insert(true);
        }
    }

    pub(crate) fn eject(&mut self) {
        if self.single_cart() {
            return self.refuse();
        }
        self.friends_room_closed();
        let cart = match &mut self.phase {
            Phase::Playing { cart } | Phase::Inserting { cart, .. } => std::mem::take(cart),
            _ => return,
        };
        self.end_link();
        self.close_game_menu();
        self.close_pause_menu();
        self.flush_eject(&cart);
        self.refusal = None;
        self.refused_from = None;
        self.phase = Phase::Ejecting {
            cart,
            t: -EJECT_HOLD_S,
        };
    }

    /// What shows over the screen for a moment or while it lasts: the gauge, the toast and the
    /// badge in the corner.
    pub fn hud(&self) -> &Hud {
        &self.hud
    }

    /// The HUD, for the frontend to hand it the faces it asks for.
    pub fn hud_mut(&mut self) -> &mut Hud {
        &mut self.hud
    }

    pub fn toast(&self) -> Option<Toast> {
        self.hud.said(self.now())
    }

    pub fn polaroid_entries(&self) -> &[StateEntry] {
        match &self.polaroids {
            Some(p) => &p.entries,
            None => &[],
        }
    }

    pub fn set_polaroid_faces(&mut self, faces: Vec<TexId>) {
        if let Some(p) = &mut self.polaroids {
            p.set_faces(faces);
        }
    }

    /// The save-state switcher while it is open.
    pub fn polaroids(&self) -> Option<&Polaroids> {
        self.polaroids.as_ref()
    }

    /// The switcher's SAVE STATES panel, uploaded as `tex`, `w` by `h` art pixels.
    pub fn set_polaroid_panel(&mut self, tex: TexId, w: u32, h: u32) {
        if let Some(p) = &mut self.polaroids {
            p.set_panel_face(tex, w, h);
        }
    }
}

/// What an autosave writes: taken already, or to be taken through a snapshot on the writer's
/// thread.
enum Taken {
    Now((Option<Vec<u8>>, Option<Vec<u8>>)),
    Later(Box<dyn Snapshot + Send>),
}

fn trusted_write(
    snapshot: &dyn Snapshot,
    state: Vec<u8>,
    verb: &str,
) -> (Option<Vec<u8>>, Option<Vec<u8>>) {
    let state = if snapshot.resume_trusted() {
        Some(state)
    } else {
        crate::log!(
            "{verb}: the core refused the resume it was given, not overwriting the saved one"
        );
        None
    };
    let sav = snapshot.save_ram();
    let sav = if snapshot.save_ram_trusted() {
        sav
    } else {
        if sav.is_some() {
            crate::log!(
                "{verb}: the core refused the save ram it was given, not overwriting the saved one"
            );
        }
        None
    };
    (state, sav)
}

fn up(level: u8, step: u8, max: u8) -> u8 {
    level.saturating_add(step).min(max)
}

/// Whether the backdrop is drawn under `phase`: under the shelf and every menu, and under a
/// cart going in or coming out, but not under a game, nor a cart resumed at boot.
pub(crate) fn backdrop_under(phase: &Phase) -> bool {
    !matches!(
        phase,
        Phase::Playing { .. }
            | Phase::Polaroids { .. }
            | Phase::Doze { .. }
            | Phase::Inserting { resumed: true, .. }
    )
}

fn system_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

fn free_stamp(ring: &StateRing, now: i64) -> String {
    let taken: Vec<String> = ring
        .list()
        .map(|l| l.into_iter().map(|e| e.stamp).collect())
        .unwrap_or_default();
    let mut secs = now;
    let mut stamp = format_stamp(secs);
    while taken.contains(&stamp) {
        secs += 1;
        stamp = format_stamp(secs);
    }
    stamp
}
