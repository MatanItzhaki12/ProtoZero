//! A disc going in: the UMD's spin as it is seated, fast at first and slowing as the game
//! loads, so the wait reads as the drive reading.

use super::*;

impl App {
    /// The UMD picked on the shelf, or going in, while its disc has no texture yet: for the
    /// frontend to make one, ahead of the game starting.
    pub fn wants_spin_disc(&self) -> Option<omega_store::Cart> {
        let c = match &self.phase {
            Phase::Inserting { cart, .. } => self.shelf().find(cart)?.0,
            Phase::Shelf => {
                let shelf = self.shelf();
                &shelf.carts[shelf.cart_at_offset(0)?]
            }
            _ => return None,
        };
        if self.spin_disc.as_ref().is_some_and(|(s, ..)| *s == c.stem) {
            return None;
        }
        (omega_ui::model_of(c) == omega_ui::CartModel::Umd).then(|| c.clone())
    }

    /// The disc of the UMD by `stem`, the same disc as a blur of rings, and the hub drawn still
    /// over it.
    pub fn set_spin_disc(&mut self, stem: String, tex: TexId, blur: TexId, hub: TexId) {
        self.spin_disc = Some((stem, tex, blur, hub));
    }

    /// The disc of the UMD going in, how far it has turned, and how far over the last frame:
    /// while it goes in.
    pub(super) fn spinning_disc(&self, stem: &str) -> Option<omega_ui::SpinningDisc> {
        if !matches!(self.phase, Phase::Inserting { .. }) {
            return None;
        }
        let (s, tex, blur, hub) = self.spin_disc.as_ref()?;
        let (age, turn) = self.spin;
        // seen turning up to 3 turns a second, a blur of rings from 9, the one into the other
        let k = ((disc_speed(age) - 3.0) / 6.0).clamp(0.0, 1.0);
        (s == stem).then_some(omega_ui::SpinningDisc {
            tex: *tex,
            turn,
            blur: *blur,
            blurred: k * k * (3.0 - 2.0 * k),
            hub: *hub,
        })
    }

    /// Whether a UMD is going in: its disc spins, and its game waits for the spin.
    pub(super) fn umd_going_in(&self) -> bool {
        match &self.phase {
            Phase::Inserting { cart, .. } => self
                .shelf()
                .find(cart)
                .is_some_and(|(c, _)| omega_ui::model_of(c) == omega_ui::CartModel::Umd),
            _ => false,
        }
    }

    /// Spins the UMD going in on by `dt`: its speed `DISC_SPIN` times 1 - e^-(t/τ)², slow off
    /// the mark and then fast to full, τ being half of `DISC_SPIN_UP`.
    pub(super) fn step_spin(&mut self, dt: f32) {
        if !self.umd_going_in() {
            self.spin = (0.0, 0.0);
            return;
        }
        let (age, turn) = self.spin;
        let age = age + dt;
        let speed = disc_speed(age);
        self.spin = (
            age,
            (turn + speed * std::f32::consts::TAU * dt) % std::f32::consts::TAU,
        );
    }

    /// How fast the UMD going in spins, in turns a second; 0 for any other.
    pub fn disc_turns(&self) -> f32 {
        if self.umd_going_in() {
            disc_speed(self.spin.0)
        } else {
            0.0
        }
    }
}

/// How fast a UMD's disc spins `age` seconds after it starts, in turns a second.
fn disc_speed(age: f32) -> f32 {
    let tau = DISC_SPIN_UP / 2.0;
    DISC_SPIN * (1.0 - (-(age / tau).powi(2)).exp())
}
