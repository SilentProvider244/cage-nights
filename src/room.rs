//! Room for the cage: parked cars and traffic go from the place before people and things come, and no new ones appear as
//! long as it stands. Whatever belongs to the player stays, and so does everything the game or another mod needs.
use crate::game::{Game, Handle};
use crate::logic::ring::{Ring, V3, flat};

/// So far around the middle nothing may park.
pub const AROUND: f32 = 15.0;
/// Somebody who drives past further out than this drives on.
const PASSING: f32 = 6.6;
/// Nobody waits longer than this for the first look.
const LATEST: f32 = 6.0;

#[derive(Default)]
pub struct Room {
    next: f32,
    /// Since the first look, and since it all began.
    looked: Option<f32>,
    age: f32,
    gone: u32,
    /// Those that stay, so each is told of once.
    stays: Vec<Handle>,
    shut: Option<(V3, V3)>,
    pub notes: Vec<String>,
}

impl Room {
    pub fn begin(&mut self, game: &mut Game, ring: Ring) {
        *self = Self::default();
        let c = ring.centre;
        let area = ([c[0] - AROUND, c[1] - AROUND, c[2] - 5.0], [c[0] + AROUND, c[1] + AROUND, c[2] + 5.0]);
        game.parking_in(area.0, area.1, false);
        self.shut = Some(area);
    }

    /// The place has been looked over: people and things may come.
    pub fn ready(&self) -> bool {
        self.looked.is_some_and(|t| t > 0.4) || self.age > LATEST
    }

    /// `near`: somebody of ours at the cage, the game lists the cars around them. `ours`: the cars of the evening.
    pub fn sweep(&mut self, game: &mut Game, dt: f32, ring: Ring, near: Option<Handle>, ours: &[Handle]) {
        self.age += dt;
        if let Some(t) = self.looked.as_mut() {
            *t += dt;
        }
        self.next -= dt;
        let Some(who) = near.filter(|_| self.next <= 0.0) else { return };
        let first = self.looked.is_none();
        // The game makes a list every time it is asked: often at first, then only now and then.
        self.next = if self.age < 4.0 { 0.5 } else { 5.0 };
        self.looked.get_or_insert(0.0);
        let mut now = 0;
        let mine = game.cars_of_the_player();
        for v in game.cars_near(who) {
            let Some(at) = game.position(v) else { continue };
            let far = flat(at, ring.centre);
            if far > AROUND || (at[2] - ring.centre[2]).abs() > 4.0 || ours.contains(&v) || self.stays.contains(&v) {
                continue;
            }
            let kind = game.kept_for(v);
            let why = if mine.contains(&v) {
                Some("the player drove it last")
            } else if game.personal(v) {
                Some("the player's own")
            } else if matches!(kind, None | Some(7 | 8)) {
                Some("the game needs it")
            } else {
                None
            };
            if let Some(why) = why {
                self.notes.push(format!("a car stays, {far:.0} m from the middle, kind {kind:?}: {why}"));
                self.stays.push(v);
                continue;
            }
            let driver = game.in_seat(v, -1);
            if driver.is_some() && far > PASSING {
                continue;
            }
            for seat in -1..3 {
                if let Some(p) = game.in_seat(v, seat).filter(|p| Some(*p) != game.player()) {
                    game.delete_ped(p);
                }
            }
            game.keep(v);
            game.delete_vehicle(v);
            if first {
                self.notes.push(format!("a car goes, {far:.0} m from the middle, kind {kind:?}, really gone: {}", !game.exists(v)));
            }
            now += 1;
        }
        self.gone += now;
        if first || now > 0 {
            self.notes.push(format!("cars in the way: {now} taken away, {} so far", self.gone));
        }
    }

    /// Parking is allowed again.
    pub fn end(&mut self, game: &mut Game) {
        if let Some((a, b)) = self.shut.take() {
            game.parking_in(a, b, true);
        }
    }
}
