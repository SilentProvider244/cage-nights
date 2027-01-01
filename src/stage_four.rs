//! Four in the cage: what the evening needs for it on the stage. Number 0 is the player.
use super::*;
use crate::logic::fray::FrayLook;

impl Stage {
    /// From now on there are four, or two again.
    pub fn for_four(&mut self, game: &mut Game, on: bool) {
        if std::mem::replace(&mut self.four, on) != on {
            self.referee_next = 0.0;
            if let Some(h) = self.referee {
                game.stop_tasks(h);
            }
        }
    }

    /// Among four there is no room for a referee: he walks out by the open gate, stands beside it and watches from there.
    /// Whoever goes down gets his eyes first.
    pub(super) fn referee_aside(&mut self, game: &mut Game, dt: f32, ring: Ring) {
        let Some((h, at)) = self.referee.and_then(|h| game.position(h).map(|at| (h, at))) else { return };
        if ring.inside(at, 0.3) {
            self.no_blow_at_referee(game);
        }
        if self.ref_out.is_none() {
            self.notes.push("the referee goes outside for the four".into());
        }
        self.ref_out = Some(0.0);
        if let Some(l) = self.ref_look.as_mut() {
            l.1 -= dt;
        }
        self.referee_next -= dt;
        if self.referee_next > 0.0 {
            return;
        }
        self.referee_next = 0.5;
        let post = self.beside_the_gate(ring);
        if !self.through_the_gate(game, h, at, ring, true) {
            return;
        }
        if flat(at, post) > 0.6 {
            game.walk(h, standing(post), 1.6, 3000);
        } else {
            self.referee_next = 1.2;
            let look = self.ref_look.filter(|l| l.1 > 0.0).map_or(ring.centre, |l| l.0);
            game.face(h, standing(look), 1200);
        }
    }

    /// Outside, next to the gate and not in its way, on the side where Crane does not stand.
    fn beside_the_gate(&self, ring: Ring) -> V3 {
        let spots = [0.47f32, -0.47].map(|a| ring.at(ring.door + a, ring.inner + 1.5));
        let crane = self.post.0;
        if flat(spots[0], crane) >= flat(spots[1], crane) { spots[0] } else { spots[1] }
    }

    /// One step of the way out of the cage or into it, which leads through the gate. True once he is on the right side.
    /// With the gate shut, or after too long, he is simply there.
    pub(super) fn through_the_gate(&mut self, game: &mut Game, h: Handle, at: V3, ring: Ring, out: bool) -> bool {
        let inside = ring.inside(at, 0.3);
        if inside != out {
            return true;
        }
        let (near, far) = (ring.at(ring.door, ring.inner - 0.8), ring.at(ring.door, ring.inner + 1.1));
        let open = self.gate.as_ref().is_none_or(|g| g.goal > 0.5);
        let waited = self.ref_out.unwrap_or(0.0);
        if !open || waited > 15.0 {
            let to = if out { self.beside_the_gate(ring) } else { ring.at(ring.door + std::f32::consts::FRAC_PI_2, ring.inner - 0.7) };
            self.notes.push(format!("the referee is put {}, gate open: {open}", if out { "outside" } else { "inside" }));
            game.place(h, standing(to), heading(to, ring.centre));
            return false;
        }
        let (first, then) = if out { (near, far) } else { (far, near) };
        game.walk(h, standing(if flat(at, first) > 0.8 { first } else { then }), 1.8, 3000);
        false
    }

    fn one_of_four(&mut self, i: usize) -> Option<&mut Person> {
        if i == 0 { self.you.as_mut() } else { self.fighters.get_mut(i).and_then(Option::as_mut) }
    }

    fn handle_of(&mut self, game: &mut Game, i: usize) -> Option<Handle> {
        self.one_of_four(i).map(|p| p.h).filter(|h| game.exists(*h))
    }

    pub fn look_at_four(&mut self, game: &mut Game, dt: f32, foes: [Option<usize>; MEN], out: [bool; MEN]) -> FrayLook {
        let mut look = FrayLook::default();
        let Some(ring) = self.ring else { return look };
        let eye = Eye { mine: self.you.map(|p| p.h), start: self.player.map_or(100, |p| p.health), live: self.live, armed: self.armed, ring };
        self.keep_check -= dt;
        let keep = self.keep_check <= 0.0;
        if keep {
            self.keep_check = 1.0;
        }
        let (mut again, mut stuck) = ([false; MEN], [false; MEN]);
        for i in 0..MEN {
            let Some(p) = self.one_of_four(i) else {
                look.f[i].gone = true;
                continue;
            };
            if out[i] {
                // Stays where they fell, until it is over.
                p.down = 14.0;
            }
            let h = p.h;
            let Some(one) = sense(game, p, dt, &eye, &mut look.f[i]) else { continue };
            look.at[i] = Some(one.at);
            (again[i], stuck[i]) = (one.again, one.stuck);
            self.refused += one.refused;
            if let Some((way, came)) = one.way {
                self.ways[way].1 += came as u32;
            }
            if keep && i > 0 && !out[i] {
                game.no_knockout(h);
            }
            if keep && out[i] {
                game.stay_down(h);
            }
        }
        for i in 0..MEN {
            // How they move, as seen from whoever they have to do with.
            let foe = foes[i].or_else(|| (1..MEN).filter(|j| *j != i && !out[*j]).min_by(|a, b| {
                let far = |j: usize| look.at[i].zip(look.at[j]).map_or(99.0, |(x, y)| flat(x, y));
                far(*a).total_cmp(&far(*b))
            }));
            let (Some(me), Some(other), Some(h)) = (look.at[i], foe.and_then(|j| look.at[j]), self.handle_of(game, i)) else { continue };
            let (v, d) = (game.velocity(h), flat(me, other).max(0.05));
            let dir = [(me[0] - other[0]) / d, (me[1] - other[1]) / d];
            let facing = game.heading(h);
            let seen = &mut look.f[i];
            seen.away = v[0] * dir[0] + v[1] * dir[1];
            seen.side = v[0] * -dir[1] + v[1] * dir[0];
            seen.faces = turn(facing, heading(me, other)) < 0.9;
        }
        self.flee_check -= dt;
        let check = self.live && self.flee_check <= 0.0;
        if check {
            self.flee_check = 1.0;
        }
        for i in 1..MEN {
            if out[i] || look.f[i].gone {
                continue;
            }
            let Some((h, foe)) = self.handle_of(game, i).zip(foes[i].and_then(|j| self.handle_of(game, j))) else { continue };
            if stuck[i] || check && game.flees(h) {
                game.stop_tasks(h);
                game.make_fighter(h);
                game.combat(h, foe);
            } else if again[i] {
                game.go_for_it(h);
                game.combat(h, foe);
            } else if self.live && let Some((me, to)) = look.at[i].zip(foes[i].and_then(|j| look.at[j])) {
                let seen = look.f[i];
                if let Some(p) = self.one_of_four(i) && close_in(game, p, &seen, foe, me, to, 1.3, dt) {
                    self.went_in += 1;
                }
            }
        }
        look
    }

    /// This one goes for that one from now on.
    pub fn target(&mut self, game: &mut Game, i: usize, foe: usize) {
        let Some((h, foe)) = self.handle_of(game, i).zip(self.handle_of(game, foe)) else { return };
        let Some(p) = self.one_of_four(i).filter(|_| i > 0) else { return };
        if p.down > 0.0 || p.rise.is_some() {
            return;
        }
        (p.still, p.sent, p.calm) = (0.0, None, CALM);
        game.go_for_it(h);
        if game.in_melee(h) { game.combat(h, foe) } else { game.into_melee(h, foe, 0) }
    }

    pub fn strike_at(&mut self, game: &mut Game, i: usize, foe: usize, moves: &[u32]) {
        let Some((h, foe)) = self.handle_of(game, i).zip(self.handle_of(game, foe)).filter(|_| i > 0) else { return };
        let calm = self.one_of_four(i).is_some_and(|p| p.calm > 0.0);
        let certain = !moves.is_empty() && certain_way(self.ways, calm, self.rng.unit());
        if certain {
            let start = self.rng.below(moves.len());
            for k in 0..moves.len().min(5) {
                if game.strike(h, moves[(start + k) % moves.len()]) {
                    self.ways[1].0 += 1;
                    if let Some(p) = self.one_of_four(i) {
                        (p.ordered, p.fresh, p.sent) = (0.6, true, Some((1, 0.0)));
                    }
                    return;
                }
            }
        }
        let Some(p) = self.one_of_four(i).filter(|p| p.calm <= 0.0) else { return };
        (p.sent, p.calm) = (Some((0, 0.0)), CALM);
        game.into_melee(h, foe, 0);
        self.ways[0].0 += 1;
    }

    /// Down for good. The others go on over them.
    pub fn fell(&mut self, game: &mut Game, i: usize) {
        let Some(p) = self.one_of_four(i) else { return };
        p.down = 14.0;
        (p.rise, p.sent, p.flat) = (None, None, 0.0);
        p.mute = p.mute.max(0.4);
        (p.stun, p.turn, p.lying, p.drops, p.knocked, p.cut) = (0.0, 9.0, 0.0, 0, false, false);
        let h = p.h;
        if i == 0 {
            game.guard(h, true);
        }
        if game.knocked_out(h) || game.out(h) {
            game.wake(h);
        }
        game.drop_down(h, i == 0);
        // The referee turns to them.
        self.ref_look = game.position(h).map(|at| (at, 3.0));
        self.referee_next = 0.0;
    }

    pub fn back_in(&mut self, game: &mut Game, i: usize, at_once: bool) {
        let Some(ring) = self.ring.filter(|_| i > 0) else { return };
        let to = standing(ring.at(self.corners[i], 1.0));
        let Some(p) = self.one_of_four(i) else { return };
        (p.mute, p.rest) = (0.5, 0.0);
        if at_once {
            game.stop_now(p.h);
            game.place(p.h, to, heading(to, ring.centre));
        } else {
            game.walk(p.h, to, 2.0, 3000);
        }
    }

    pub fn hurt_by(&mut self, game: &mut Game, by: usize, hard: bool) {
        let by = self.handle_of(game, by);
        let Some(you) = self.you.as_mut() else { return };
        you.mute = 0.25;
        let h = you.h;
        if game.health(h) > 30 {
            game.nick(h, by.unwrap_or(h), if hard { 4 } else { 2 });
        }
        game.shake(if hard { 0.45 } else { 0.2 });
    }

    /// The winner cheers, whoever lies there gets up, and the player first.
    pub fn four_done(&mut self, game: &mut Game, winner: Option<usize>) {
        self.live = false;
        let start = self.player.map_or(100, |p| p.health);
        for i in 0..MEN {
            let Some(p) = self.one_of_four(i) else { continue };
            if p.down > 0.0 || p.rise.is_some() {
                let full = if i == 0 { start } else { TOUGH };
                begin_rise(game, p, full);
            } else if i > 0 {
                game.stop_tasks(p.h);
                game.scenario(p.h, if winner == Some(i) { "stand_cheer" } else { "stand_armscrossed" });
            }
        }
    }

    pub fn last_look_at(&mut self, game: &mut Game, i: usize) {
        let Some((ring, of)) = self.ring.zip(self.handle_of(game, i)) else { return };
        self.look_closely(game, ring, of);
    }
}
