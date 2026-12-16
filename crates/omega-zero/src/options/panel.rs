//! The Settings panel drawn: a row a line, the lit one under the cursor, a QR code and the
//! note under them, and the arrows of a list longer than the panel.

use super::*;

/// A panel in `pal`, every value between carets while its row is lit, and the lit row's note.
pub fn options_panel_face(view: &OptionsView, pal: &Palette) -> UndoFace {
    options_panel_face_w(view, pal, PANEL_W)
}

/// As [`options_panel_face`], `w` art pixels wide: the cart editor's narrower panel, beside the
/// cart rather than over it.
pub fn options_panel_face_w(view: &OptionsView, pal: &Palette, w: u32) -> UndoFace {
    let rows_h = rows_height(view.lines.len());
    let held = rows_h
        + view
            .qr
            .as_ref()
            .map_or(0, |qr| qr.side() + crate::hint::QR_GAP);
    let mut panel = panel_face(
        w,
        panel_height(
            held + notes_height(1 + crate::pause_menu::web_lines(view.web.as_deref()).len()),
        ),
        view.title,
        true,
        pal,
    );
    if let Some(qr) = &view.qr {
        let [wx, wy, ww, _] = panel.well;
        let side = qr.side();
        qr.draw(
            &mut panel.face,
            wx + ww.saturating_sub(side) / 2,
            wy + rows_h + crate::hint::QR_GAP / 2,
        );
    }
    for (i, (row, label, value)) in view.lines.iter().enumerate() {
        let [x, y, w, _] = row_rect(panel.well, i as u32);
        let face = row_face(
            w,
            &Row {
                label,
                value: (!value.is_empty()).then_some(value.as_str()),
                lit: i == view.lit,
                carets: row.carets(),
                opens: row.opens(),
                dim: row.heading() || view.dim.contains(row),
                caret_room: false,
            },
            pal,
        );
        over(&mut panel.face, &face, x, y);
    }
    // a list longer than the panel says so at the end of the note's line, clear of the rows: an
    // arrow up for rows above, one down for rows below, in the dim colour the note is in
    let [wx, wy, ww, _] = panel.well;
    let right = wx as i32 + ww as i32;
    let y = wy as i32 + (held + NOTE_GAP) as i32 + 3;
    if view.above {
        scroll_mark(&mut panel.face, right - 20, y, true, pal.dim);
    }
    if view.below {
        scroll_mark(&mut panel.face, right - 11, y, false, pal.dim);
    }
    // the note stops short of the arrows
    let note = match view.above || view.below {
        true => crate::screens::lone::fitted(&view.note, ww.saturating_sub(NOTE_X + 24)),
        // cut to the well, as a narrow panel's may need
        false => crate::screens::lone::fitted(&view.note, ww.saturating_sub(NOTE_X)),
    };
    let mut said = vec![note];
    said.extend(crate::pause_menu::web_lines(view.web.as_deref()));
    notes(&mut panel, &said, held + NOTE_GAP, pal);
    panel.face
}

/// A small arrow, 7 art pixels wide and 4 tall, from `(x, y)`: pointing up, or down.
fn scroll_mark(face: &mut UndoFace, x: i32, y: i32, up: bool, colour: [u8; 3]) {
    for row in 0..4 {
        let half = if up { row } else { 3 - row };
        omega_ui::kit::pixel::fill(face, [x + 3 - half, y + row, 2 * half + 1, 1], colour);
    }
}
