//! Two parked cars with their lights on the cage. Only where there is level ground for them, and never in anybody's way.
use crate::game::{Game, Handle, Made};
use crate::logic::ring::{Ring, V3, heading};

/// What people who go to a cage fight drive.
const MODELS: [u64; 4] = [0xAC66_DA55_BED1_EB5F, 0xE10E_C779_8610_3679, 0x81BD_C927_EE9C_8D03, 0x4A10_7770_FE63_D53A];
/// From the middle of the cage: behind the last row.
const OUT: f32 = 13.0;

enum Car {
    /// Model, place, heading.
    Wanted(u64, V3, f32),
    Ordered(u64, V3, f32),
    /// How long it still settles, and where it belongs.
    Here(Handle, f32, V3),
}

#[derive(Default)]
pub struct Cars {
    all: Vec<Car>,
    /// Ordered, but the cage is gone: taken away as soon as they come.
    late: Vec<(u64, f32)>,
    /// Models that were asked for.
    models: Vec<u64>,
    pub notes: Vec<String>,
}

impl Cars {
    /// Looks for room on both sides, away from the door.
    pub fn plan(&mut self, game: &mut Game, ring: Ring, taken: &[V3], pick: usize) {
        for (k, side) in [2.0f32, -2.0].into_iter().enumerate() {
            // A little further round when something is in the way.
            let spot = [0.0, 0.3, -0.3, 0.6, -0.6, 0.9].into_iter().flat_map(|d| [0.0, 2.0].map(|o| (d, o))).find_map(|(d, further)| {
                let a = side + d * side.signum();
                let at = ring.at(ring.door + a, OUT + further);
                let turn = heading(at, ring.centre);
                let (s, c) = turn.sin_cos();
                let mut z = at[2];
                for (long, wide) in [(0.0, 0.0), (3.0, 1.3), (3.0, -1.3), (-3.0, 1.3), (-3.0, -1.3)] {
                    let p = [at[0] - s * long + c * wide, at[1] + c * long + s * wide];
                    let low = game.ground([p[0], p[1], ring.centre[2] + 1.2])?;
                    let high = game.ground([p[0], p[1], ring.centre[2] + 4.0])?;
                    if (low - high).abs() > 0.15 || (low - ring.centre[2]).abs() > 0.7 {
                        return None;
                    }
                    if long == 0.0 {
                        z = low;
                    }
                }
                let free = taken.iter().all(|t| crate::logic::ring::flat(*t, at) > 4.2) && !game.on_road(at) && !game.occupied([at[0], at[1], z + 1.0], 3.6);
                free.then_some(([at[0], at[1], z], turn))
            });
            if let Some((at, turn)) = spot {
                self.all.push(Car::Wanted(MODELS[(pick + k) % MODELS.len()], at, turn));
            }
        }
        self.notes.push(format!("cars: room for {}", self.all.len()));
    }

    pub fn work(&mut self, game: &mut Game, dt: f32) {
        for car in &mut self.all {
            match car {
                Car::Wanted(model, at, turn) => {
                    if !game.request_model(*model) {
                        *car = Car::Here(Handle([0, 0]), -1.0, [0.0; 3]);
                        continue;
                    }
                    if !self.models.contains(model) {
                        self.models.push(*model);
                    }
                    if !game.model_loaded(*model) {
                        continue;
                    }
                    // On its own wheels: with one height for all, a big one began in the ground and was thrown over.
                    let Some((low, high)) = game.model_size(*model).filter(|(low, high)| high[1] - low[1] < 6.4) else {
                        self.notes.push("a car of no known size".into());
                        *car = Car::Here(Handle([0, 0]), -1.0, [0.0; 3]);
                        continue;
                    };
                    let _ = high;
                    let at = &[at[0], at[1], at[2] - low[2] + 0.06];
                    // Somebody has parked or stands there by now.
                    if game.occupied([at[0], at[1], at[2] + 0.3], 3.2) {
                        self.notes.push("no car: somebody is there".into());
                        *car = Car::Here(Handle([0, 0]), -1.0, [0.0; 3]);
                        continue;
                    }
                    if let Some(id) = game.order_vehicle(*model, *at, *turn) {
                        *car = Car::Ordered(id, *at, *turn);
                        // One at a time.
                        break;
                    }
                }
                Car::Ordered(id, at, turn) => match game.vehicle(*id) {
                    Made::Wait => {}
                    Made::Lost => {
                        self.notes.push("a car did not come".into());
                        *car = Car::Here(Handle([0, 0]), -1.0, [0.0; 3]);
                    }
                    Made::Here(h) => {
                        game.keep(h);
                        game.show(h);
                        game.place(h, *at, *turn);
                        game.parked(h);
                        game.settle(h);
                        *car = Car::Here(h, 1.5, *at);
                    }
                },
                // It settles on its wheels, and stays there.
                Car::Here(h, t, at) if *t > 0.0 => {
                    *t -= dt;
                    let Some(now) = game.position(*h) else { continue };
                    let off = crate::logic::ring::flat(now, *at).max((now[2] - at[2]).abs());
                    let stands = *t > 0.0 || game.on_wheels(*h);
                    if off > 0.7 || !stands {
                        // Better none than one on its roof.
                        self.notes.push(format!("a car stands upright: {stands}, {off:.1} m off: taken away"));
                        game.delete_vehicle(*h);
                        *car = Car::Here(Handle([0, 0]), -1.0, [0.0; 3]);
                    } else if *t <= 0.0 {
                        game.freeze(*h, true);
                        self.notes.push(format!("a car stands upright: true, {off:.2} m off, lights on the cage"));
                    }
                }
                Car::Here(..) => {}
            }
        }
    }

    pub fn handles(&self) -> Vec<Handle> {
        self.all.iter().filter_map(|c| if let Car::Here(h, ..) = c { h.some() } else { None }).collect()
    }

    /// Takes away what still comes although nobody wants it any more.
    pub fn sweep(&mut self, game: &mut Game, dt: f32) {
        self.late.retain_mut(|(id, t)| {
            *t += dt;
            match game.vehicle(*id) {
                Made::Here(h) => game.delete_vehicle(h),
                Made::Wait if *t < 30.0 => return true,
                _ => {}
            }
            false
        });
    }

    pub fn away(&mut self, game: &mut Game) {
        for car in self.all.drain(..) {
            match car {
                Car::Wanted(..) => {}
                Car::Ordered(id, ..) => self.late.push((id, 0.0)),
                Car::Here(h, ..) if h.0 != [0, 0] && game.exists(h) => game.delete_vehicle(h),
                Car::Here(..) => {}
            }
        }
        for model in self.models.drain(..) {
            game.release_model(model);
        }
    }
}
