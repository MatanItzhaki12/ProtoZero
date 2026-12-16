//! The questions over a screen, baked while one is up: the FAVORITES panel asking whether to
//! take a game's star off, and a screen of Settings, or RECENTS, asking before it deletes,
//! replaces or forgets (options/ask.rs). Each is baked again for another question or palette.

use omega_gfx::Compositor;

use crate::app::App;
use crate::frontend::lone::Baked;
use crate::screens::question::question_face;
use crate::screens::unfavorite::unfavorite_face;

pub(crate) fn sync_unfavorite(app: &mut App, compositor: &mut Compositor, state: &mut Baked<u8>) {
    if !app.unfavorite_asked() {
        return;
    }
    let pal = app.palette();
    if let Some(panel) = state.bake(compositor, app.palette_colour(), |_| unfavorite_face(pal)) {
        app.set_unfavorite_panel(panel);
    }
}

pub(crate) fn sync_ask(
    app: &mut App,
    compositor: &mut Compositor,
    state: &mut Baked<(&'static str, &'static str, u8)>,
) {
    let Some(ask) = app.asking() else {
        return;
    };
    let pal = app.palette();
    let baked = state.bake(
        compositor,
        (ask.title(), ask.question(), app.palette_colour()),
        |(title, question, _)| question_face(title, question, pal),
    );
    if let Some(panel) = baked {
        app.set_ask_panel(panel);
    }
}
