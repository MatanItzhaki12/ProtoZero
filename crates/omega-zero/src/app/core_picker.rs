//! The core picker: the board a system's cores sit on as chips, opened on a cart with more
//! than one core to run it, drawn, steered and written as the cart's core.

use super::*;

impl App {
    pub fn core_picker(&self) -> Option<Core> {
        self.core_picker.map(|p| p.seat())
    }

    pub fn core_picker_chip(&self) -> Option<Chip> {
        self.core_picker.map(|p| p.chip(self.now()))
    }

    pub fn set_core_board_faces(&mut self, board: TexId, lid: TexId) {
        self.core_board_face = Some(board);
        self.core_lid_face = Some(lid);
        self.core_faces_stem = self.selected_stem().map(str::to_string);
    }

    /// The core picker's parts: each core's socket and named chip, indexed by `Core::index`; the
    /// blank chip in the air and its shadow, both sized for the GBA board's sockets; and the
    /// lid's shadow.
    pub fn set_core_part_faces(
        &mut self,
        sockets: Vec<TexId>,
        chips: Vec<TexId>,
        blank: TexId,
        [chip_shadow, lid_shadow]: [TexId; 2],
    ) {
        self.core_socket_faces = sockets;
        self.core_chip_faces = chips;
        self.core_blank_chip_face = Some(blank);
        self.core_chip_shadow_face = Some(chip_shadow);
        self.core_lid_shadow_face = Some(lid_shadow);
    }

    /// The blank chip in the air and its shadow for a board whose sockets are not the GBA's,
    /// such as the SNES's, each sized for them.
    pub fn set_chip_faces_for(&mut self, sockets: Sockets, blank: TexId, shadow: TexId) {
        self.core_chip_faces_for
            .retain(|(fits, _, _)| *fits != sockets);
        self.core_chip_faces_for.push((sockets, blank, shadow));
    }

    /// The blank chip and its shadow that fit `sockets`.
    fn chip_faces_for(&self, sockets: Sockets) -> (Option<TexId>, Option<TexId>) {
        if sockets == GBA_SOCKETS {
            return (self.core_blank_chip_face, self.core_chip_shadow_face);
        }
        self.core_chip_faces_for
            .iter()
            .find(|(fits, _, _)| *fits == sockets)
            .map_or((None, None), |(_, blank, shadow)| {
                (Some(*blank), Some(*shadow))
            })
    }

    pub(crate) fn core_picker_shown(&self) -> Option<CorePicker> {
        self.core_picker.filter(|p| !p.waiting())
    }

    /// The model the cart the shelf is on stands as.
    fn selected_model(&self) -> CartModel {
        self.shelf()
            .model_at(self.shelf().index)
            .unwrap_or(CartModel::Gba)
    }

    pub(super) fn draw_core_picker(&self, picker: &CorePicker, out: &mut Vec<Draw>) {
        let now = self.now();
        let progress = picker.openness(now);
        let lift = lift_of(progress);
        let (rest, scale) = self.shelf().selected_at();
        // The cart leaves the shelf held the way it was swaying there, and squares up as it
        // opens.
        let pose = self.shelf().pose().toward_rest(lift);
        let model = self.selected_model();
        let shelf = model_cart_at(model, rest, scale);
        let shelf = Placed {
            y: shelf.y - pose.lift,
            ..shelf
        };
        let board = board_from(shelf, progress);
        let zoom = board_zoom(board);
        let ready = self.core_faces_ready();
        let cores = picker.cores();
        let sockets = sockets_of(cores[0]);

        if ready {
            if let Some(tex) = self.core_board_face {
                out.push(posed_face(
                    (board.x, board.y, board.w, board.h),
                    tex,
                    1.0,
                    0.0,
                    pose.yaw,
                ));
            }
            // the parts are pixel art like the board, a texel to `px` screen pixels as it is
            // drawn, each put down on whole art pixels
            let px = SPRITE_PX as f32 * zoom;
            for (core, u) in cores.iter().zip(sockets.u) {
                let Some(tex) = self.core_socket_faces.get(core.index()).copied() else {
                    continue;
                };
                let (x, y) = on_board(board, u, sockets.v);
                out.push(Draw::Tex {
                    x: even(x),
                    y: even(y),
                    w: sockets.w as f32 * px,
                    h: sockets.h as f32 * px,
                    tex,
                    alpha: 1.0,
                });
            }

            // the chip crosses and hops a whole art pixel at a time, level: a turned face
            // would leave the grid
            let chip = picker.chip(now);
            let (first, second) = (sockets.chip_u(0), sockets.chip_u(1));
            let u = (first + (second - first) * chip.across).round();
            let hop = (HOP_LIFT * chip.lift).round();
            let (blank, shadow) = self.chip_faces_for(sockets);
            if hop > 0.0 {
                if let Some(tex) = shadow {
                    let (x, y) = on_board(board, u + SHADOW_AT[0], sockets.chip_v() + SHADOW_AT[1]);
                    out.push(Draw::Tex {
                        x: even(x),
                        y: even(y),
                        w: sockets.shadow_w() as f32 * px,
                        h: SHADOW_H as f32 * px,
                        tex,
                        alpha: stepped(chip.lift * lift),
                    });
                }
            }
            let face = match chip.seated {
                Some(core) => self.core_chip_faces.get(core.index()).copied(),
                None => blank,
            };
            if let Some(tex) = face {
                let (x, y) = on_board(board, u, sockets.chip_v() - hop);
                out.push(Draw::Tex {
                    x: even(x + chip.shake),
                    y: even(y),
                    w: sockets.chip_w as f32 * px,
                    h: sockets.chip_h as f32 * px,
                    tex,
                    alpha: 1.0,
                });
            }
        }

        // the lid's shadow, a dithered block at the size it rests at, fading in steps as it lifts
        if let Some(tex) = self.core_lid_shadow_face {
            let (lid, _) = lid_of(model, shelf, progress);
            let (w, h) = (
                (LID_SHADOW_W * SPRITE_PX) as f32,
                (LID_SHADOW_H * SPRITE_PX) as f32,
            );
            out.push(Draw::Tex {
                x: even(lid.x + (lid.w - w) / 2.0),
                y: even(lid.y + lid.h + LID_SHADOW_DROP - h / 2.0),
                w,
                h,
                tex,
                alpha: stepped(lift),
            });
        }

        let meshed = self.selected_stem().and_then(|stem| {
            let (_, face) = self.shelf().find(stem)?;
            face.zip(self.shelf().mesh_for(stem))
        });
        let (lid, turn) = lid_of(model, shelf, progress);
        if let Some((tex, mesh)) = meshed {
            // the lid is the cart itself, sides and all, in the model the shelf drew it with
            out.push(posed_cart(
                (lid.x, lid.y, lid.w, lid.h),
                mesh,
                tex,
                [1.0; 4],
                turn,
                pose.yaw,
            ));
        } else if ready {
            if let Some(tex) = self.core_lid_face {
                // the lid's face is padded `TURN_PAD` texels each side, so it can turn unclipped
                let face_w = model_box(model).0 as f32;
                let at = grown(lid, TURN_PAD as f32 * lid.w / face_w);
                push_lid(out, (at.x, at.y, at.w, at.h), tex, turn, pose.yaw);
            }
        } else if let Some((_, Some(tex))) = self
            .selected_stem()
            .and_then(|stem| self.shelf().find(stem))
        {
            push_lid(out, (lid.x, lid.y, lid.w, lid.h), tex, turn, pose.yaw);
        }
    }

    /// Opens the core picker over the cart the shelf is on, with a socket for each core that runs
    /// its system; a system with one core has nothing to pick, and START does nothing.
    pub(super) fn open_core_picker(&mut self) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let Some(cart) = self.shelf().carts.get(self.shelf().index) else {
            return;
        };
        let cores = Core::for_platform(cart.platform);
        if cores.len() < 2 {
            return;
        }
        let seat = omega_store::core_for_platform(&root, &cart.stem, cart.platform);
        let default = omega_store::default_core(&root, cart.platform);
        let switched = seat != default;
        let now = self.now();
        let mut picker = CorePicker::open(cores, seat, default, now);
        // a game switched by hand: Y puts it back on the default
        if switched {
            self.hud
                .toast(Toast::Emulator("Y puts it on the default"), now);
        }
        if self.core_faces_ready() {
            picker.start(now);
        }
        self.core_picker = Some(picker);
        self.shelf_mut().release_hold();
        self.play_held = None;
    }

    pub(super) fn core_faces_ready(&self) -> bool {
        self.core_faces_stem
            .as_deref()
            .is_some_and(|stem| self.selected_stem() == Some(stem))
    }

    pub(super) fn core_picker_input(&mut self, action: Action) {
        let press = match action {
            Action::GbaDown(Btn::Left) | Action::ShelfLeft => Press::Left,
            Action::GbaDown(Btn::Right) | Action::ShelfRight => Press::Right,
            Action::GbaDown(Btn::A) => Press::Keep,
            Action::GbaDown(Btn::B) => Press::Back,
            Action::GbaDown(Btn::Y) => Press::Default,
            _ => return,
        };
        let now = self.now();
        let Some(picker) = &mut self.core_picker else {
            return;
        };
        let outcome = picker.press(press, now);
        if let Outcome::Write(core) = outcome {
            self.write_core(core);
        }
    }

    /// Keeps `core` for the cart the shelf is on: its system's default is kept as none, so the
    /// cart follows the default wherever Settings moves it.
    fn write_core(&self, core: Core) {
        let (Some(root), Some(cart)) = (
            self.root.clone(),
            self.shelf().carts.get(self.shelf().index),
        ) else {
            return;
        };
        let written = match core == omega_store::default_core(&root, cart.platform) {
            true => omega_store::clear_selected_core(&root, &cart.stem),
            false => omega_store::write_selected_core(&root, &cart.stem, core),
        };
        if let Err(e) = written {
            crate::log!("core: could not write selected_core.ini: {e}");
        }
    }
}

/// The core picker's lid, the cart's own face, turned `turn` as it lifts and spun `yaw` as it
/// leaves the shelf. Unspun, it is drawn exactly as it was before carts swayed.
fn push_lid(out: &mut Vec<Draw>, at: (f32, f32, f32, f32), tex: TexId, turn: f32, yaw: f32) {
    let (x, y, w, h) = at;
    push_cart_side(out, at, tex, turn, yaw, 1.0, 1.0);
    out.push(match yaw == 0.0 {
        true => Draw::Turned {
            x,
            y,
            w,
            h,
            tex,
            alpha: 1.0,
            turn,
        },
        false => posed_face(at, tex, 1.0, turn, yaw),
    });
}
