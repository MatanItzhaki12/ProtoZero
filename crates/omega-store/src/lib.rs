//! What omega-zero keeps on the card: the games found in `Games/`, read from their headers,
//! the settings in `Config/omega-zero.state`, save states and their ring, each system's core
//! and the per-game choices, and the files written whole or not at all. Nothing here draws or
//! plays; every type is plain data, tested on its own.

mod app_state;
mod atomic;
mod backdrop;
mod blending;
pub mod cart_shell;
mod config;
mod core;
mod font;
pub mod gb;
mod gb_palette;
mod gba;
pub mod ini;
pub mod nds;
mod platform;
pub mod ps1;
pub mod psp;
mod region;
mod ring;
mod scan;
mod screen_filter;
pub mod snes;
mod stamp;
mod theme;

pub use app_state::{
    app_state_text, kept_text, online_name, online_password, read_app_state, state_path,
    write_app_state, AppState, AUTO_BACKUPS, AUTO_BACKUPS_DEFAULT, BLUE_LIGHT_MAX, BRIGHTNESS_MAX,
    FF_SPEEDS, FF_SPEED_DEFAULT, LID_OFF_MINUTES, MENU_VOLUME_DEFAULT, MENU_VOLUME_MAX,
    UTC_OFFSET_MAX, UTC_OFFSET_MIN, VOLUME_MAX,
};
pub use atomic::{
    atomic_write, atomic_write_dated, read_replaced, replace_write, replace_write_paced,
};
pub use backdrop::{
    colour_index, colour_key, custom_colour, custom_hue, BackdropStyle, BACKDROP_COLOURS,
    COLOUR_COUNT, CUSTOM_HUES, CUSTOM_STEP,
};
pub use blending::Blending;
pub use cart_shell::{
    write_choice, Outline, ShellChoice, ShellFinish, CART_SHELL_FILE, LABELS_SHELL_FILE,
    SLOT_SHELL_FILE,
};
pub use config::{move_config, CONFIG_DIR};
pub use core::{
    clear_selected_core, core_for, core_for_platform, default_core, read_selected_cores,
    switched_core, write_default_core, write_selected_core, Core, DEFAULT_CORE_FILE,
    SELECTED_CORE_FILE,
};
pub use font::Font;
pub use gb_palette::{GbColors, GbPalette};
pub use gba::{header_clean, header_code, header_title};
pub use platform::Platform;
pub use region::Region;
pub use ring::{StateEntry, StateRing, RING_MAX};
pub use scan::{initial, is_hidden, scan, sort_key, Cart, StoreError};
pub use screen_filter::ScreenFilter;
pub use stamp::{
    civil_from_days, days_from_civil, days_in_month, format_stamp, parse_stamp, stamp_now,
};
pub use theme::{Theme, THEME_FILE};
