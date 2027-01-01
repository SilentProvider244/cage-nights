//! Four in the cage, everyone against everyone, the last one on their feet wins. As pure logic, like a bout: told what can
//! be seen, answers with orders and news. Number 0 is the player. Whoever goes down here stays down.
use super::bout::{ORDER_RANGE, PLAYER_HP, REACH, Seen, Style};
use super::ring::{V3, flat};
use super::rng::Rng;

pub const MEN: usize = 4;
/// Their bars against those of a bout: three of them in a row would be too much otherwise.
const SHORT: f32 = 0.8;
/// And so hard they hit.
const SOFT: f32 = 1.1;
/// Blows of the player closer together than this are one.
const GROUP: f32 = 0.25;
/// From here on everybody hits harder, and then it is called.
const LATE: f32 = 100.0;
const TOO_LATE: f32 = 240.0;
/// An order nobody followed after this long is forgotten.
const UNHEARD: f32 = 0.9;
/// Out of the cage for so long is out of the fight.
const AWAY: f32 = 12.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct FrayLook {
    pub at: [Option<V3>; MEN],
    pub f: [Seen; MEN],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    /// This one goes for that one now.
    Target(usize, usize),
    Strike(usize, usize),
    Hit { on: usize, by: usize, took: f32, hard: bool, by_game: bool },
    /// Down for good, and who did it.
    Out(usize, usize),
    Return(usize, bool),
    ComeBack(u32),
    LastTwo,
    /// The last one standing.
    Won(usize),
    Off(&'static str),
}

#[derive(Clone, Copy, Debug)]
struct Swing {
    t: f32,
    heavy: bool,
    done: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Man {
    pub hp: f32,
    pub max: f32,
    pub out: bool,
    pub beat: u32,
    pub thrown: u32,
    pub landed: u32,
    pub foe: Option<usize>,
    style: Option<Style>,
    next: f32,
    waiting: Option<f32>,
    swing: Option<Swing>,
    since_swing: f32,
    /// Seconds until they look around for somebody else.
    look_round: f32,
    since_task: f32,
    /// Blows taken without an answer of their own, and how long ago the last one was.
    unanswered: u32,
    since_hit: f32,
    stun: f32,
    /// The player's blow on them that is still being added up.
    group: Option<(f32, i32)>,
    outside: f32,
    gone_for: f32,
}

pub struct Fray {
    pub m: [Man; MEN],
    pub age: f32,
    pub over: bool,
    hurt: f32,
    begun: bool,
    told_two: bool,
    said: u32,
    rng: Rng,
}

impl Fray {
    pub fn new(player: f32, styles: [Style; 3], hurt: f32, seed: u64) -> Self {
        let man = |style: Option<Style>, hp: f32, max: f32| Man {
            hp, max, out: false, beat: 0, thrown: 0, landed: 0, foe: None, style, next: 1.5, waiting: None, swing: None, since_swing: 99.0, look_round: 0.0, since_task: 99.0,
            unanswered: 0, since_hit: 99.0, stun: 0.0, group: None, outside: 0.0, gone_for: 0.0,
        };
        let [a, b, c] = styles.map(|s| man(Some(s), s.hp * SHORT, s.hp * SHORT));
        Self { m: [man(None, player.clamp(1.0, PLAYER_HP), PLAYER_HP), a, b, c], age: 0.0, over: false, hurt, begun: false, told_two: false, said: 0, rng: Rng::new(seed) }
    }

    pub fn standing(&self) -> usize {
        self.m.iter().filter(|m| !m.out).count()
    }

    pub fn stop(&mut self, why: &'static str) -> Vec<News> {
        if std::mem::replace(&mut self.over, true) { Vec::new() } else { vec![News::Off(why)] }
    }

    fn end(&mut self, out: &mut Vec<News>) {
        if self.over {
            return;
        }
        let best = (0..MEN).filter(|i| !self.m[*i].out).max_by(|a, b| (self.m[*a].hp / self.m[*a].max).total_cmp(&(self.m[*b].hp / self.m[*b].max)));
        self.over = true;
        out.push(best.map_or(News::Off("nobody stands"), News::Won));
    }

    pub fn tick(&mut self, dt: f32, look: &FrayLook) -> Vec<News> {
        let mut out = Vec::new();
        if self.over || !dt.is_finite() || dt <= 0.0 {
            return out;
        }
        let dt = dt.min(0.25);
        self.age += dt;
        // Pairs to begin with: nobody is jumped by three at the first bell.
        if !std::mem::replace(&mut self.begun, true) {
            for (i, foe) in [(1, 0), (2, 3), (3, 2)] {
                self.go_for(i, foe, &mut out);
            }
        }
        for i in 0..MEN {
            self.presence(i, dt, look, &mut out);
        }
        for i in 1..MEN {
            self.swings(i, dt, look, &mut out);
        }
        self.player(dt, look, &mut out);
        for i in 1..MEN {
            self.steer(i, dt, look, &mut out);
        }
        if self.m[0].out || self.standing() < 2 || self.age > TOO_LATE {
            self.end(&mut out);
        } else if self.standing() == 2 && !std::mem::replace(&mut self.told_two, true) {
            out.push(News::LastTwo);
        }
        out
    }

    /// Gone, really dead, or out of the cage.
    fn presence(&mut self, i: usize, dt: f32, look: &FrayLook, out: &mut Vec<News>) {
        let seen = look.f[i];
        if self.m[i].out || self.over {
            return;
        }
        let m = &mut self.m[i];
        m.gone_for = if seen.gone || seen.dead { m.gone_for + dt } else { 0.0 };
        if m.gone_for > 1.0 {
            if i == 0 {
                out.extend(self.stop("the player is gone"));
            } else {
                // Nobody did it: whoever was after them gets no credit either.
                self.m[i].out = true;
                out.push(News::Out(i, i));
            }
            return;
        }
        if seen.in_ring || seen.gone {
            m.outside = 0.0;
            if i == 0 {
                self.said = 0;
            }
            return;
        }
        let before = m.outside;
        m.outside += dt;
        let now = m.outside;
        if i == 0 {
            let left = (AWAY - now).ceil().max(0.0) as u32;
            if left != self.said && left < 10 {
                self.said = left;
                out.push(News::ComeBack(left));
            }
        } else if before < 1.5 && now >= 1.5 {
            out.push(News::Return(i, false));
        } else if before < 4.0 && now >= 4.0 || before < 8.0 && now >= 8.0 {
            out.push(News::Return(i, true));
        }
        if now >= AWAY {
            self.m[i].out = true;
            out.push(News::Out(i, i));
        }
    }

    fn gap(look: &FrayLook, a: usize, b: usize) -> f32 {
        look.at[a].zip(look.at[b]).map_or(99.0, |(x, y)| flat(x, y))
    }

    fn land(&mut self, on: usize, by: usize, took: f32, hard: bool, by_game: bool, out: &mut Vec<News>) {
        let took = took * if self.age > LATE { 1.6 } else { 1.0 };
        self.m[by].landed += 1;
        let v = &mut self.m[on];
        v.hp = (v.hp - took).max(0.0);
        v.unanswered = if v.since_hit < 1.2 { v.unanswered + 1 } else { 1 };
        v.since_hit = 0.0;
        // Only the first blows of a flurry hold anybody up.
        if v.unanswered < 3 {
            v.stun = 0.3;
        }
        // Somebody else is hitting them: that one gets the attention, most of the time.
        let turns = v.style.is_some() && v.foe != Some(by) && v.since_task > 3.0 && self.rng.chance(0.5);
        out.push(News::Hit { on, by, took, hard, by_game });
        if self.m[on].hp <= 0.0 {
            self.m[on].out = true;
            self.m[on].swing = None;
            self.m[by].beat += 1;
            out.push(News::Out(on, by));
        } else if turns {
            self.m[on].look_round = 9.0;
            self.go_for(on, by, out);
        }
    }

    fn swings(&mut self, i: usize, dt: f32, look: &FrayLook, out: &mut Vec<News>) {
        let seen = look.f[i];
        let m = &mut self.m[i];
        m.since_swing += dt;
        m.since_hit += dt;
        m.stun = (m.stun - dt).max(0.0);
        if let Some(t) = m.waiting.as_mut() {
            *t += dt;
        }
        let (Some(style), false) = (m.style, m.out) else { return };
        match m.swing.as_mut() {
            None if seen.swing && !seen.floored => {
                let heavy = self.rng.chance(style.heavy);
                let m = &mut self.m[i];
                m.swing = Some(Swing { t: 0.0, heavy, done: false });
                (m.waiting, m.since_swing, m.unanswered) = (None, 0.0, 0);
                m.thrown += 1;
            }
            None => {}
            Some(s) => {
                s.t += dt;
                if !seen.swing && (s.done || s.t > 0.7) || s.t > 2.2 && !seen.swing {
                    m.swing = None;
                } else if s.t > 2.2 && seen.fresh {
                    *s = Swing { t: 0.0, heavy: s.heavy, done: false };
                }
            }
        }
        let Some(s) = self.m[i].swing.filter(|s| !s.done && s.t >= if s.heavy { 0.42 } else { 0.32 }) else { return };
        if let Some(w) = self.m[i].swing.as_mut() {
            w.done = true;
        }
        let Some(foe) = self.m[i].foe.filter(|f| !self.m[*f].out) else { return };
        let (gap, other) = (Self::gap(look, i, foe), look.f[foe]);
        if gap > REACH || !seen.faces && gap > 0.9 || other.floored {
            return;
        }
        let p = style.aim * if other.away > 1.2 { 0.55 } else if other.side.abs() > 1.4 { 0.7 } else { 1.0 } * if self.m[i].stun > 0.0 { 0.5 } else { 1.0 };
        if !self.rng.chance(p) {
            return;
        }
        let took = style.power * SOFT * self.rng.range(0.85, 1.2) * if s.heavy { 1.6 } else { 1.0 } * if foe == 0 { self.hurt } else { 1.0 };
        self.land(foe, i, took, s.heavy, other.lost > 0, out);
    }

    /// The player's blows are read off the health the game took from somebody near them, while a punch was under way.
    fn player(&mut self, dt: f32, look: &FrayLook, out: &mut Vec<News>) {
        let me = look.f[0];
        self.m[0].since_hit += dt;
        self.m[0].since_swing = if me.swing { 0.0 } else { self.m[0].since_swing + dt };
        if self.m[0].out {
            return;
        }
        // Of several near ones who lost something in the same moment, the nearest was hit by the player.
        let busy = self.m[0].since_swing < 0.5 && !me.armed;
        let hit = (1..MEN).filter(|i| !self.m[*i].out && look.f[*i].lost > 0 && busy && Self::gap(look, 0, *i) < 2.4)
            .min_by(|a, b| Self::gap(look, 0, *a).total_cmp(&Self::gap(look, 0, *b)));
        for i in 1..MEN {
            if hit == Some(i) && self.m[i].group.is_none() {
                self.m[i].group = Some((0.0, 0));
                self.m[0].thrown += 1;
            }
            let Some((t, sum)) = self.m[i].group.as_mut() else { continue };
            *t += dt;
            if hit == Some(i) {
                *sum += look.f[i].lost;
            }
            if *t < GROUP {
                continue;
            }
            let sum = *sum;
            self.m[i].group = None;
            let (took, hard) = match sum {
                ..=14 => (4.5, false),
                15..=34 => (6.5, false),
                _ => (9.5, true),
            };
            if !self.m[i].out {
                self.land(i, 0, took, hard, true, out);
            }
        }
    }

    fn go_for(&mut self, i: usize, foe: usize, out: &mut Vec<News>) {
        let m = &mut self.m[i];
        m.foe = Some(foe);
        m.since_task = 0.0;
        m.waiting = None;
        out.push(News::Target(i, foe));
    }

    fn steer(&mut self, i: usize, dt: f32, look: &FrayLook, out: &mut Vec<News>) {
        if self.m[i].out || self.over {
            return;
        }
        let seen = look.f[i];
        let m = &mut self.m[i];
        m.look_round -= dt;
        m.since_task += dt;
        let lost = m.foe.is_none_or(|f| self.m[f].out);
        if lost || self.m[i].look_round <= 0.0 && self.m[i].swing.is_none() {
            self.m[i].look_round = self.rng.range(10.0, 16.0);
            // The nearest, but rather somebody who has nobody else on them.
            let mut best = (f32::MAX, None);
            for j in (0..MEN).filter(|j| *j != i && !self.m[*j].out) {
                let crowd = (1..MEN).filter(|k| *k != i && !self.m[*k].out && self.m[*k].foe == Some(j)).count() as f32;
                let cost = Self::gap(look, i, j) + 2.6 * crowd + 2.0 * self.rng.unit();
                if cost < best.0 {
                    best = (cost, Some(j));
                }
            }
            if let Some(j) = best.1.filter(|j| lost || Some(*j) != self.m[i].foe) {
                self.go_for(i, j, out);
                return;
            }
        }
        let Some(foe) = self.m[i].foe else { return };
        let m = &mut self.m[i];
        if seen.floored || !seen.in_ring || seen.gone {
            m.waiting = None;
            return;
        }
        if m.waiting.is_some_and(|t| t > UNHEARD) {
            m.waiting = None;
            m.next = 1.5;
        }
        // Has not thrown anything for long: told again whom to fight.
        if m.since_swing > 7.0 && m.since_task > 7.0 {
            self.go_for(i, foe, out);
            return;
        }
        let Some(style) = m.style else { return };
        let pressed = m.unanswered >= 3;
        if m.stun > 0.0 || seen.swing || m.swing.is_some() || seen.react && !pressed || m.waiting.is_some() || look.f[foe].floored {
            return;
        }
        m.next -= dt;
        if pressed {
            m.next = m.next.min(0.1);
        }
        if m.next > 0.0 || Self::gap(look, i, foe) > ORDER_RANGE {
            return;
        }
        let pace = style.pace[0] + (style.pace[1] - style.pace[0]) * self.rng.unit();
        let m = &mut self.m[i];
        m.next = pace;
        m.waiting = Some(0.0);
        out.push(News::Strike(i, foe));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::roster::trained;

    /// Everybody walks to whom they are after. `skill`: seconds between the player's punches, none for somebody who only stands.
    fn play(seed: u64, tier: u32, skill: Option<f32>) -> (Fray, Vec<News>) {
        let mut rng = Rng::new(seed ^ 0xABC);
        let mut who = [0; 3];
        for k in 0..3 {
            who[k] = rng.below(22);
        }
        let mut f = Fray::new(PLAYER_HP, who.map(|w| trained(w, tier, 0)), 1.0, seed);
        let mut at: [V3; MEN] = [[2.5, 0.0, 0.0], [-2.5, 0.0, 0.0], [0.0, 2.5, 0.0], [0.0, -2.5, 0.0]];
        let mut swing = [0.0f32; MEN];
        let (mut punch, mut all, dt) = (1.0, Vec::new(), 1.0 / 30.0);
        for _ in 0..(300.0 / dt) as u32 {
            let mut look = FrayLook { at: at.map(Some), f: [Seen { in_ring: true, faces: true, ..Seen::default() }; MEN] };
            for i in 0..MEN {
                swing[i] = (swing[i] - dt).max(0.0);
                look.f[i].swing = swing[i] > 0.0;
                look.f[i].floored = f.m[i].out;
                let foe = if i == 0 { (1..MEN).filter(|j| !f.m[*j].out).min_by(|a, b| flat(at[0], at[*a]).total_cmp(&flat(at[0], at[*b]))) } else { f.m[i].foe };
                let Some(foe) = foe.filter(|_| !f.m[i].out) else { continue };
                let d = flat(at[i], at[foe]);
                if d > 1.2 && (i > 0 || skill.is_some()) {
                    for k in 0..2 {
                        at[i][k] += (at[foe][k] - at[i][k]) / d * 2.2 * dt;
                    }
                }
                if i == 0 && let Some(every) = skill {
                    punch -= dt;
                    if punch <= 0.0 && d < 1.5 {
                        punch = every;
                        swing[0] = 0.4;
                        look.f[0].swing = true;
                        look.f[foe].lost = if rng.chance(0.8) { 25 } else { 0 };
                    }
                }
            }
            for n in f.tick(dt, &look) {
                if let News::Strike(i, _) = n && rng.chance(0.6) {
                    swing[i] = 0.7;
                }
                all.push(n);
            }
            if f.over {
                return (f, all);
            }
        }
        panic!("it never ends");
    }

    fn wins(tier: u32, skill: Option<f32>) -> f32 {
        (0..300).filter(|s| matches!(play(*s, tier, skill).1.last(), Some(News::Won(0)))).count() as f32 / 300.0
    }

    #[test]
    fn a_fair_chance_for_somebody_who_boxes() {
        let all: Vec<_> = (0..5).map(|t| (wins(t, Some(1.3)), wins(t, Some(0.8)))).collect();
        println!("usual and quick player by rung: {all:.2?}, standing there: {:.2}", wins(2, None));
        for (t, (usual, quick)) in all.iter().enumerate() {
            assert!((0.12..0.92).contains(usual), "rung {t}: {usual}");
            assert!(quick > usual && *quick < 0.99, "rung {t}: {quick}");
        }
        assert!(all[0].0 > all[4].0);
        assert!(wins(2, None) < 0.05, "won by doing nothing");
    }

    #[test]
    fn one_is_left_and_the_count_is_right() {
        for seed in 0..200 {
            let (f, all) = play(seed, 2, Some(1.0));
            let outs: Vec<_> = all.iter().filter_map(|n| if let News::Out(i, by) = n { Some((*i, *by)) } else { None }).collect();
            assert!(outs.iter().enumerate().all(|(k, o)| outs[..k].iter().all(|p| p.0 != o.0)), "out twice: {outs:?}");
            let Some(News::Won(w)) = all.last() else { panic!("{:?}", all.last()) };
            assert!(!f.m[*w].out && f.over);
            assert!(*w != 0 || f.standing() == 1 || f.age > TOO_LATE);
            assert_eq!(f.m.iter().map(|m| m.beat).sum::<u32>() as usize, outs.iter().filter(|o| o.0 != o.1).count());
            // Nobody gets an order after they are out.
            let mut out = [false; MEN];
            for n in &all {
                match n {
                    News::Out(i, _) => out[*i] = true,
                    News::Strike(i, j) | News::Target(i, j) => assert!(!out[*i] && !out[*j] && i != j && *i > 0, "{n:?}"),
                    _ => {}
                }
            }
        }
    }

    /// The player is not the only one they go for.
    #[test]
    fn they_fight_each_other() {
        let (mut on_me, mut all) = (0, 0);
        for seed in 0..100 {
            for n in play(seed, 2, Some(1.3)).1 {
                if let News::Hit { on, by: 1.., .. } = n {
                    all += 1;
                    on_me += (on == 0) as u32;
                }
            }
        }
        let share = on_me as f32 / all as f32;
        assert!((0.2..0.6).contains(&share), "{share}");
    }

    #[test]
    fn nobody_waits_for_somebody_who_is_gone() {
        let s = trained(3, 2, 0);
        let mut f = Fray::new(100.0, [s; 3], 1.0, 4);
        let mut look = FrayLook { at: [[2.0, 0.0, 0.0], [-2.0, 0.0, 0.0], [0.0, 2.0, 0.0], [0.0, -2.0, 0.0]].map(Some), f: [Seen { in_ring: true, ..Seen::default() }; MEN] };
        look.f[2].gone = true;
        look.f[3].in_ring = false;
        let all: Vec<_> = (0..1000).flat_map(|_| f.tick(0.033, &look)).collect();
        assert!(all.contains(&News::Out(2, 2)) && all.contains(&News::Out(3, 3)) && all.contains(&News::Return(3, true)), "{all:?}");
        look.f[0].gone = true;
        let all: Vec<_> = (0..100).flat_map(|_| f.tick(0.033, &look)).collect();
        assert_eq!(all.last(), Some(&News::Off("the player is gone")));
        assert!(f.tick(0.033, &look).is_empty() && f.stop("x").is_empty());
    }
}
