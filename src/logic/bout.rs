//! One bout as pure logic. Each frame it is told what can be seen in the game and answers with orders and news.
//!
//! Both corners have a bar of their own; the health in the game is only a sensor. A blow of a fighter the game steers
//! counts when a swing was seen, the range, the angle and the movement fit, or the game itself took health for it.
use super::rng::Rng;

pub const PLAYER_HP: f32 = 100.0;
/// Blows land up to here (metres between the two bodies).
pub const REACH: f32 = 1.9;
/// Orders to swing are given from here.
pub const ORDER_RANGE: f32 = 1.7;
const GROUP: f32 = 0.25;
const STUCK_SWING: f32 = 2.2;
/// Closer together than this, no swing for so long and no blow taken for so long: they hang on to each other. Somebody who
/// only takes a breath between two punches is not parted from anybody.
const CLINCH: (f32, f32, f32) = (0.8, 4.0, 2.8);
/// An order nobody followed after this long is given again.
const UNHEARD: f32 = 0.9;
/// Out of a flinch the game follows at once or not at all.
const UNHEARD_PRESSED: f32 = 0.45;
/// Whoever took so many blows without a swing of their own hits back through the next ones.
const ENOUGH: u32 = 3;
/// Blows closer together than this are a flurry (seconds), and from the fourth on there is less behind them.
const FLURRY: f32 = 1.1;
/// A flinch of the game is over after so long, and before that no order is followed.
const COVER: f32 = 0.7;
/// The button does nothing until the answer has come, and never longer than this: more than that feels broken.
const COVER_MOST: f32 = 1.4;
/// A blow begins 0.14 to 0.27 s after its order. Told again before that, it never comes.
const UNHEARD_COVERED: f32 = 0.38;
/// Closer together than this: the button is never let go. Measured at 0.73.
const STORM: f32 = 0.85;
const HASTY: f32 = 0.55;
/// So many in a row at an ordinary pace, and they cover up as well.
const SERIES: u32 = 6;
/// From the third of those on hardly anything is behind them.
const MASHED: f32 = 0.3;
/// So many of those are caught with the arms, and more by those who are good at it.
const BLOCKS: f32 = 0.42;
/// What still gets through the arms.
const THROUGH: f32 = 0.92;
/// A blow into the middle of it hurts more.
const RUNS_INTO: f32 = 1.35;
/// Whoever hammered away stands wide open to the answer out of the cover.
const OPEN_TO: f32 = 1.7;
/// A fighter gets a new task at most this often.
pub const TASK_GAP: f32 = 4.0;
const COUNT_TO: f32 = 10.0;
const COUNT_SPEED: f32 = 1.15;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    A,
    B,
}

impl Side {
    pub fn other(self) -> Self {
        match self {
            Side::A => Side::B,
            Side::B => Side::A,
        }
    }

    pub fn i(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    Light,
    Solid,
    Heavy,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    /// Seconds between two ordered swings.
    pub pace: [f32; 2],
    /// Damage of a plain blow.
    pub power: f32,
    /// Share of blows that land on somebody who stands still in reach.
    pub aim: f32,
    /// Share of swings that are heavy.
    pub heavy: f32,
    /// Chance to cover up after being hit three times in a row.
    pub guard: f32,
    /// Bar length.
    pub hp: f32,
    /// How fast the tank empties, 1.0 is normal.
    pub burn: f32,
    /// Swings in a row at somebody who just hammers away.
    pub answers: u32,
}

/// What a steered fighter is up to. It changes every few seconds, by how the bout goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Plan {
    #[default]
    Box,
    /// Smells blood: more swings, less care.
    Press,
    /// Hides behind the arms, gets the breath back and answers.
    Cover,
    /// Nothing left to lose.
    AllIn,
}

/// What is seen of one fighter this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Seen {
    /// Performs a melee action that is no reaction.
    pub swing: bool,
    /// Performs a melee action that answers one (flinch, block, dodge).
    pub react: bool,
    /// The player holds the button that blocks.
    pub blocks: bool,
    /// Lies or falls.
    pub floored: bool,
    /// The game calls this fighter knocked out or dead.
    pub out_cold: bool,
    /// Really dead.
    pub dead: bool,
    /// Health the game took since the last frame.
    pub lost: i32,
    /// Metres per second away from the opponent.
    pub away: f32,
    /// Metres per second sideways.
    pub side: f32,
    /// Looks at the opponent.
    pub faces: bool,
    pub in_ring: bool,
    /// Does not exist any more.
    pub gone: bool,
    /// The game took an order to swing since the last frame.
    pub fresh: bool,
    /// Holds something that is no fist: what it does to the other one is not counted.
    pub armed: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Look {
    pub dist: f32,
    pub f: [Seen; 2],
    /// Presses of the get-up button since the last frame.
    pub mash: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Knockout,
    CountedOut,
    ThreeDowns,
    Points,
    Disqualified,
    LeftTheRing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Win(Side, How),
    Draw,
    /// No result: stakes go back.
    NoContest(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Bell(u32),
    RoundOver(u32),
    /// Start or keep fighting: full new task.
    Engage(Side),
    /// Swing now.
    Strike(Side, bool),
    /// Send back to the middle; `true` puts the fighter there at once.
    Return(Side, bool),
    /// Walk to the own corner for the break.
    Corner(Side),
    Swing(Side),
    Missed(Side),
    /// Who was hit, how hard, taken off the bar, and whether the game did it itself.
    Hit { on: Side, weight: Weight, took: f32, blocked: bool, by_game: bool },
    /// Hit cleanly: no order for so many seconds.
    Stagger(Side, f32),
    Guard(Side),
    /// Covers up after a flurry of the player, for at least so long, and hits back out of it: `fists_rest` until then.
    Covers(Side, f32),
    /// Puts the arms up: the next blow, if it comes soon, is caught.
    ArmsUp(Side),
    /// They hang on to each other, mostly on the floor: the game lets nobody go by itself. The referee parts them.
    Apart(Side),
    /// The cover is over after so long, with or without a blow of theirs.
    Turn(Side, f32, bool),
    Plan(Side, Plan),
    Tired(Side),
    LastStand(Side),
    Down(Side, u32),
    Count(Side, u32),
    Up(Side),
    /// Hit somebody on the floor: 1 warning, 2 point off, 3 disqualified.
    Foul(Side, u32),
    /// The player is outside: seconds left.
    ComeBack(u32),
    Over(End),
}

#[derive(Clone, Copy, Debug)]
struct Swing {
    t: f32,
    heavy: bool,
    done: bool,
    was_ordered: bool,
    /// Thrown into a flurry of the other one, who runs right into it.
    answer: bool,
}

#[derive(Clone, Copy, Debug, Default)]
struct Group {
    t: f32,
    sum: i32,
    cold: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Corner {
    pub style: Option<Style>,
    pub hp: f32,
    pub max: f32,
    pub tank: f32,
    pub downs: u32,
    pub thrown: u32,
    pub landed: u32,
    pub ordered: u32,
    pub refused: u32,
    pub dealt: f32,
    pub fouls: u32,
    pub guard: f32,
    pub tired: bool,
    points_off: f32,
    swing: Option<Swing>,
    since_swing: f32,
    next: f32,
    waiting: Option<(f32, bool)>,
    since_task: f32,
    misses: u32,
    hits_row: u32,
    /// Blows taken since their own last swing.
    unanswered: u32,
    since_hit: f32,
    /// Blows of the flurry they are in, answered or not.
    in_flurry: u32,
    /// Blows with no breath between them, and how many of those they take before they cover up.
    storm: u32,
    bears: u32,
    /// Their turn: since when they cover up.
    turn: Option<f32>,
    /// It was plain hammering that made them cover up.
    hammered: bool,
    /// The arms are up for the next blow, for this long.
    arms: f32,
    /// So many answers to it are out, and more follow.
    answers: u32,
    group: Option<Group>,
    last_stand: Option<f32>,
    out_for: f32,
    cold_lock: f32,
    counter: bool,
    /// Consecutive refused orders.
    dry: u32,
    /// How long the current reaction runs.
    react_for: f32,
    dead_for: f32,
    /// Reels from a clean blow for this long: hits nobody and starts nothing.
    stun: f32,
    /// Comes out of the guard with an answer that blows do not stop any more, for this long.
    steady: f32,
    pub plan: Plan,
    plan_for: f32,
}

impl Swing {
    fn hangs(&self) -> bool {
        self.done && self.t > STUCK_SWING
    }
}

impl Corner {
    fn new(style: Option<Style>, hp: f32, max: f32) -> Self {
        Self {
            style, hp, max, tank: 100.0, downs: 0, thrown: 0, landed: 0, ordered: 0, refused: 0, dealt: 0.0, fouls: 0,
            guard: 0.0, tired: false, points_off: 0.0, swing: None, since_swing: 99.0, next: 1.2, waiting: None,
            since_task: 0.0, misses: 0, hits_row: 0, unanswered: 0, since_hit: 99.0, in_flurry: 0, storm: 0, bears: 4, turn: None, hammered: false, arms: 0.0, answers: 0, group: None, last_stand: None, out_for: 0.0, cold_lock: 0.0, counter: false,
            dry: 0, react_for: 0.0, dead_for: 0.0, stun: 0.0, steady: 0.0, plan: Plan::Box, plan_for: 4.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    Fight,
    /// Who lies there, how long, and how far the player's get-up bar is.
    Count { down: Side, t: f32, will: f32 },
    /// Somebody gets up; it goes on when both stand.
    Reset(f32),
    Break(f32),
    Over(End),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rules {
    pub rounds: u32,
    pub round_len: f32,
    pub break_len: f32,
    pub max_downs: u32,
    /// Damage dealt by steered fighters, 1.0 is normal.
    pub hurt: f32,
}

impl Default for Rules {
    fn default() -> Self {
        Self { rounds: 3, round_len: 60.0, break_len: 9.0, max_downs: 3, hurt: 1.0 }
    }
}

pub struct Bout {
    pub c: [Corner; 2],
    pub phase: Phase,
    pub round: u32,
    pub clock: f32,
    pub rules: Rules,
    /// Total time, for the log and the safety stop.
    pub age: f32,
    rng: Rng,
    begun: bool,
    warned: f32,
    outside: f32,
    outside_said: u32,
    get_up_at: f32,
}

impl Bout {
    /// Corner A is the player when `player` is given (the bar to start with), else both are steered.
    pub fn new(a: Result<f32, Style>, b: Style, rules: Rules, seed: u64) -> Self {
        let a = match a {
            Ok(hp) => Corner::new(None, hp.clamp(1.0, PLAYER_HP), PLAYER_HP),
            Err(style) => Corner::new(Some(style), style.hp, style.hp),
        };
        Self {
            c: [a, Corner::new(Some(b), b.hp, b.hp)],
            phase: Phase::Fight,
            round: 1,
            clock: rules.round_len,
            rules,
            age: 0.0,
            rng: Rng::new(seed),
            begun: false,
            warned: 0.0,
            outside: 0.0,
            outside_said: 0,
            get_up_at: 0.0,
        }
    }

    pub fn over(&self) -> Option<End> {
        if let Phase::Over(end) = self.phase { Some(end) } else { None }
    }

    /// Points so far: damage dealt, less penalties.
    pub fn points(&self, side: Side) -> f32 {
        let c = &self.c[side.i()];
        c.dealt - c.points_off + 12.0 * self.c[side.other().i()].downs as f32
    }

    /// Ends the bout from outside. Later calls change nothing.
    pub fn stop(&mut self, why: &'static str) -> Vec<Event> {
        let mut out = Vec::new();
        self.finish(End::NoContest(why), &mut out);
        out
    }

    fn finish(&mut self, end: End, out: &mut Vec<Event>) {
        if self.over().is_none() {
            self.phase = Phase::Over(end);
            out.push(Event::Over(end));
        }
    }

    pub fn tick(&mut self, dt: f32, look: &Look) -> Vec<Event> {
        let mut out = Vec::new();
        if self.over().is_some() || !dt.is_finite() || dt <= 0.0 {
            return out;
        }
        // A long hitch must not skip a whole count.
        let dt = dt.min(0.25);
        self.age += dt;
        if !self.begun {
            self.begun = true;
            out.push(Event::Bell(1));
            for s in [Side::A, Side::B] {
                self.engage(s, &mut out);
            }
        }
        for s in [Side::A, Side::B] {
            if look.f[s.i()].gone {
                self.finish(End::NoContest(if self.c[s.i()].style.is_some() { "a fighter is gone" } else { "the player is gone" }), &mut out);
                return out;
            }
        }
        // Really dead and not coming back: nothing to count.
        for s in [Side::A, Side::B] {
            let c = &mut self.c[s.i()];
            c.dead_for = if look.f[s.i()].dead { c.dead_for + dt } else { 0.0 };
            if c.dead_for > 1.5 {
                let end = if c.style.is_none() {
                    End::NoContest("the player died")
                } else {
                    End::Win(s.other(), How::Knockout)
                };
                self.finish(end, &mut out);
                return out;
            }
        }
        if self.outside(dt, look, &mut out) {
            return out;
        }
        match self.phase {
            Phase::Fight => self.fight(dt, look, &mut out),
            Phase::Count { down, t, will } => self.count(dt, look, down, t, will, &mut out),
            Phase::Reset(t) => {
                // Nobody boxes on with somebody who is still on the way up. Minus eleven seconds: something is stuck, on with it.
                let lies = look.f.iter().any(|f| f.floored);
                self.phase = if t > dt || lies && t > -11.0 { Phase::Reset(t - dt) } else { Phase::Fight };
                self.drain_groups();
                if self.phase == Phase::Fight {
                    for s in [Side::A, Side::B] {
                        self.engage(s, &mut out);
                    }
                }
            }
            Phase::Break(t) => {
                self.drain_groups();
                if t > dt {
                    self.phase = Phase::Break(t - dt);
                } else {
                    self.round += 1;
                    self.clock = self.rules.round_len;
                    self.phase = Phase::Fight;
                    out.push(Event::Bell(self.round));
                    for s in [Side::A, Side::B] {
                        self.engage(s, &mut out);
                    }
                }
            }
            Phase::Over(_) => {}
        }
        out
    }

    fn drain_groups(&mut self) {
        for c in &mut self.c {
            c.group = None;
            c.swing = None;
            c.waiting = None;
        }
    }

    fn engage(&mut self, s: Side, out: &mut Vec<Event>) {
        let c = &mut self.c[s.i()];
        if c.style.is_some() {
            c.since_task = 0.0;
            c.next = c.next.max(0.9);
            out.push(Event::Engage(s));
        }
    }

    /// Everybody has to stay in the ring. True when the bout ended.
    fn outside(&mut self, dt: f32, look: &Look, out: &mut Vec<Event>) -> bool {
        for s in [Side::A, Side::B] {
            let seen = &look.f[s.i()];
            let c = &mut self.c[s.i()];
            if c.style.is_none() {
                if seen.in_ring || matches!(self.phase, Phase::Break(_)) {
                    self.outside = 0.0;
                    self.outside_said = 0;
                    continue;
                }
                self.outside += dt;
                let left = (12.0 - self.outside).ceil().max(0.0) as u32;
                if left != self.outside_said && left < 10 {
                    self.outside_said = left;
                    out.push(Event::ComeBack(left));
                }
                if self.outside >= 12.0 {
                    self.finish(End::Win(s.other(), How::LeftTheRing), out);
                    return true;
                }
                continue;
            }
            if seen.in_ring {
                c.out_for = 0.0;
                continue;
            }
            let before = c.out_for;
            c.out_for += dt;
            let passed = |t: f32| before < t && c.out_for >= t;
            if passed(1.5) {
                c.since_task = 0.0;
                out.push(Event::Return(s, false));
            } else if passed(4.0) || passed(7.0) || passed(10.0) {
                c.since_task = 0.0;
                out.push(Event::Return(s, true));
            } else if c.out_for >= 13.0 {
                // Whoever keeps out of the cage has lost it.
                self.finish(End::Win(s.other(), How::LeftTheRing), out);
                return true;
            }
        }
        false
    }

    fn fight(&mut self, dt: f32, look: &Look, out: &mut Vec<Event>) {
        self.warned -= dt;
        for s in [Side::A, Side::B] {
            self.swings(dt, look, s, out);
            if self.phase != Phase::Fight {
                return;
            }
            self.sensor(dt, look, s, out);
            if self.phase != Phase::Fight {
                return;
            }
        }
        for s in [Side::A, Side::B] {
            self.steer(dt, look, s, out);
            if self.phase != Phase::Fight {
                return;
            }
        }
        self.clock -= dt;
        if self.clock <= 0.0 {
            out.push(Event::RoundOver(self.round));
            if self.round >= self.rules.rounds {
                let gap = self.points(Side::A) - self.points(Side::B);
                let end = if gap.abs() < 3.0 {
                    End::Draw
                } else {
                    End::Win(if gap > 0.0 { Side::A } else { Side::B }, How::Points)
                };
                self.finish(end, out);
                return;
            }
            self.phase = Phase::Break(self.rules.break_len);
            self.drain_groups();
            for s in [Side::A, Side::B] {
                let c = &mut self.c[s.i()];
                c.hp = (c.hp + c.max * 0.12).min(c.max);
                c.tank = (c.tank + 45.0).min(100.0);
                c.tired = false;
                c.guard = 0.0;
                if c.style.is_some() {
                    out.push(Event::Corner(s));
                }
            }
        }
    }

    /// Sees swings begin, and settles blows of steered fighters.
    fn swings(&mut self, dt: f32, look: &Look, s: Side, out: &mut Vec<Event>) {
        let seen = look.f[s.i()];
        let foe = look.f[s.other().i()];
        let steered = self.c[s.i()].style;
        let c = &mut self.c[s.i()];
        c.react_for = if seen.react { c.react_for + dt } else { 0.0 };
        c.since_swing += dt;
        // The game can call a fighter busy for good. Only an order it took starts a new swing then.
        if seen.fresh && c.swing.is_some_and(|w| w.hangs()) {
            c.swing = None;
        }
        let ordered = c.waiting;
        if let Some((t, heavy)) = c.waiting {
            c.waiting = Some((t + dt, heavy));
        }
        // The game took health although no swing was seen: there was one.
        let felt = steered.is_some() && foe.lost > 0 && look.dist < REACH + 0.6 && c.since_swing > 1.2;
        match c.swing.as_mut() {
            None if seen.swing || felt => {
                let heavy = match (ordered, steered) {
                    (Some((_, heavy)), _) => heavy,
                    (None, Some(style)) => self.rng.chance(style.heavy * 0.6),
                    _ => false,
                };
                c.swing = Some(Swing { t: 0.0, heavy, done: false, was_ordered: ordered.is_some(), answer: c.unanswered >= ENOUGH });
                c.waiting = None;
                c.since_swing = 0.0;
                c.thrown += 1;
                c.dry = 0;
                // Several in a row, then it starts anew.
                let more = steered.map_or(0, |st| st.answers);
                c.answers = if c.unanswered >= ENOUGH && c.answers + 1 < more { c.answers + 1 } else { 0 };
                c.unanswered = if c.answers > 0 { ENOUGH } else { 0 };
                let burn = steered.map_or(0.0, |st| st.burn);
                c.tank = (c.tank - burn * if heavy { 9.0 } else { 5.0 }).max(0.0);
                out.push(Event::Swing(s));
            }
            None => {}
            Some(swing) => {
                swing.t += dt;
                // The flag can hang: a swing is over after a while, whatever the game says.
                if (!seen.swing && swing.done) || (!seen.swing && swing.t > 0.7) || swing.t > STUCK_SWING {
                    if swing.done || steered.is_none() {
                        // A hanging flag must fall before the next swing counts.
                        if !seen.swing {
                            c.swing = None;
                        }
                    } else if !seen.swing {
                        c.swing = None;
                    }
                }
            }
        }
        let Some(style) = steered else { return };
        let Some(swing) = self.c[s.i()].swing.filter(|w| !w.done) else { return };
        // Whoever is being hit does not hit: the blow they were about to land is gone.
        if self.c[s.i()].stun > 0.0 {
            if let Some(w) = self.c[s.i()].swing.as_mut() {
                w.done = true;
            }
            return;
        }
        let due = if swing.heavy { 0.42 } else { 0.32 };
        let by_game = foe.lost > 0 && look.dist < REACH + 0.6;
        if swing.t < due && !by_game {
            return;
        }
        if let Some(w) = self.c[s.i()].swing.as_mut() {
            w.done = true;
        }
        if foe.floored {
            return;
        }
        if !by_game {
            let c = &self.c[s.i()];
            let reach = look.dist <= REACH && (seen.faces || look.dist < 0.9);
            let mut p = style.aim;
            if foe.away > 1.2 {
                p *= 0.55;
            } else if foe.side.abs() > 1.4 {
                p *= 0.7;
            }
            if look.f[s.other().i()].swing {
                p *= 1.15;
            }
            if c.tired {
                p *= 0.85;
            }
            // Whoever is hammered and answers out of the cover finds the other one wide open.
            let open = c.turn.is_some() && look.dist <= REACH + 0.3;
            if !open && (!reach || (c.misses < 3 && !self.rng.chance(p))) {
                if reach {
                    self.c[s.i()].misses += 1;
                }
                out.push(Event::Missed(s));
                return;
            }
        }
        self.c[s.i()].misses = 0;
        let mut took = style.power * self.rng.range(0.85, 1.2) * self.rules.hurt;
        if swing.heavy {
            took *= 1.7;
        }
        if self.c[s.i()].turn.is_some() {
            took *= if self.c[s.i()].hammered { OPEN_TO } else { 1.0 };
        } else if swing.answer {
            took *= RUNS_INTO;
        }
        if self.c[s.i()].last_stand.is_some_and(|t| t > 0.0) {
            took *= 1.15;
        }
        if self.c[s.i()].tired {
            took *= 0.8;
        }
        // A block or dodge shows as a reaction that began after the swing did, before anything landed.
        let answer = foe.react && self.c[s.other().i()].react_for <= swing.t + 0.1;
        // The player blocks with a button. Without it, a flinch of somebody who hammers away is no block.
        let hammers = self.c[s.i()].turn.is_some() || self.c[s.i()].since_hit < STORM;
        let answer = if self.c[s.other().i()].style.is_none() { foe.blocks || answer && !hammers } else { answer };
        let blocked = answer && !by_game || self.c[s.other().i()].guard > 0.0;
        if blocked {
            took *= 0.3;
        }
        let weight = if blocked { Weight::Light } else if swing.heavy { Weight::Heavy } else { Weight::Solid };
        self.land(s.other(), weight, took, blocked, by_game, out);
    }

    /// The player gets no punch through now: the other one covers up, or their answer is on its way.
    pub fn fists_rest(&self) -> bool {
        self.phase == Phase::Fight && self.c.iter().any(|c| c.turn.is_some())
    }

    #[cfg(feature = "auto")]
    pub fn never_covers(&mut self) {
        self.c[1].storm = 0;
    }

    /// Reads the player's blows off the health the game took. Several cuts close together are one blow.
    fn sensor(&mut self, dt: f32, look: &Look, attacker: Side, out: &mut Vec<Event>) {
        if self.c[attacker.i()].style.is_some() {
            return;
        }
        let on = attacker.other();
        let seen = look.f[on.i()];
        let armed = {
            // Nobody else is in the cage, so what the game took near the player came from the player.
            look.dist < 3.2 && !look.f[attacker.i()].armed
        };
        let v = &mut self.c[on.i()];
        v.cold_lock -= dt;
        let cold = seen.out_cold && v.cold_lock <= 0.0;
        if cold {
            v.cold_lock = 2.0;
        }
        if v.group.is_none() && armed && (seen.lost > 0 || cold) {
            v.group = Some(Group::default());
        }
        let Some(g) = v.group.as_mut() else { return };
        g.t += dt;
        g.sum += seen.lost.max(0);
        g.cold |= cold;
        if g.t < GROUP {
            return;
        }
        let g = *g;
        v.group = None;
        let guard = v.guard > 0.0;
        let tired = v.tired;
        let hasty = v.since_hit < FLURRY && v.in_flurry >= 3;
        let mashed = v.since_hit < STORM && v.storm >= 2;
        v.in_flurry = if v.since_hit < FLURRY { v.in_flurry + 1 } else { 1 };
        v.storm = if v.since_hit < STORM { v.storm + 1 } else { 1 };
        let caught = v.style.map_or(0.0, |s| (BLOCKS + s.guard * 0.2).min(0.5));
        // Seen before it happens: the arms went up after the blow before this one.
        let arms = v.arms > 0.0 && !guard && !g.cold;
        v.arms = if self.rng.chance(caught) { FLURRY } else { 0.0 };
        let up = v.arms > 0.0;
        let (weight, mut took) = match g.sum {
            _ if g.cold => (Weight::Heavy, 11.0),
            ..=14 => (Weight::Light, 4.5),
            15..=34 => (Weight::Solid, 6.5),
            _ => (Weight::Heavy, 9.5),
        };
        if guard {
            took *= 0.35;
        } else if arms && !mashed {
            took *= THROUGH;
        }
        if tired {
            took *= 1.25;
        }
        if guard {
        } else if mashed {
            took *= MASHED;
        } else if hasty && !arms {
            took *= HASTY;
        }
        self.land(on, weight, took, guard || arms, true, out);
        if up && self.phase == Phase::Fight && self.c[on.i()].turn.is_none() {
            out.push(Event::ArmsUp(on));
        }
        // In the real game every blow makes them flinch, and nothing they are told gets them out of it: whoever kept the
        // button going landed sixty-four blows and took three. So a flurry ends, and the other one has a turn.
        if self.phase == Phase::Fight && self.over().is_none() && (self.c[on.i()].storm >= self.c[on.i()].bears || self.c[on.i()].in_flurry >= SERIES) {
            let (bears, long) = (3 + self.rng.below(2) as u32, self.rng.range(2.2, 2.8));
            let v = &mut self.c[on.i()];
            (v.hammered, v.in_flurry) = (v.storm >= v.bears, 0);
            (v.storm, v.bears, v.stun, v.waiting, v.hits_row) = (0, bears, 0.0, None, 0);
            // Out of the flinch first, then an answer and mostly another one.
            (v.unanswered, v.answers, v.tired) = (ENOUGH, 0, false);
            (v.guard, v.counter, v.next, v.steady) = (COVER, true, 0.0, long);
            v.turn = Some(0.0);
            // A swing that was on its way is stopped by the blow before.
            if let Some(w) = v.swing.as_mut() {
                w.done = true;
            }
            out.push(Event::Covers(on, COVER));
        }
    }

    fn land(&mut self, on: Side, weight: Weight, took: f32, blocked: bool, by_game: bool, out: &mut Vec<Event>) {
        let by = on.other();
        {
            let a = &mut self.c[by.i()];
            a.landed += 1;
            a.dealt += took;
            a.hits_row = 0;
        }
        let roll = self.rng.unit();
        let v = &mut self.c[on.i()];
        v.hp -= took;
        v.hits_row += 1;
        // Only a flurry counts. Whoever takes their time between blows meets the usual opponent.
        v.unanswered = if v.since_hit < FLURRY { v.unanswered + 1 } else { 1 };
        v.since_hit = 0.0;
        v.tank = (v.tank - took * 0.3).max(0.0);
        out.push(Event::Hit { on, weight, took, blocked, by_game });
        if v.hp <= 0.0 {
            v.hp = 0.0;
            v.downs += 1;
            v.guard = 0.0;
            v.hits_row = 0;
            let n = v.downs;
            out.push(Event::Down(on, n));
            self.drain_groups();
            if n >= self.rules.max_downs {
                self.finish(End::Win(by, How::ThreeDowns), out);
                return;
            }
            // Steered fighters get up later each time, and sometimes not at all.
            let stays = self.c[on.i()].style.is_some() && self.rng.chance(0.2 + 0.25 * (n - 1) as f32);
            self.get_up_at = if stays { f32::INFINITY } else { self.rng.range(4.0, 6.5) + n as f32 };
            self.warned = 0.8;
            self.phase = Phase::Count { down: on, t: 0.0, will: 0.0 };
            return;
        }
        if let Some(style) = v.style {
            if !blocked && weight != Weight::Light && v.guard <= 0.0 && v.steady <= 0.0 && v.unanswered <= ENOUGH {
                let long = if weight == Weight::Heavy { 0.5 } else { 0.35 };
                v.stun = v.stun.max(long);
                // The next blows do not hold them up any more: hit again and again they still get to answer.
                v.steady = long + 1.4;
                v.waiting = None;
                v.next = v.next.max(long + 0.1);
                if let Some(w) = v.swing.as_mut() {
                    w.done = true;
                }
                out.push(Event::Stagger(on, long));
            }
            // Three in a row may bring the arms up, the fourth always does: nobody is beaten without an answer.
            let (from, more) = match v.plan {
                Plan::Box => (3, 0.0),
                Plan::Press => (3, -0.1),
                Plan::Cover => (2, 0.3),
                Plan::AllIn => (4, 0.0),
            };
            if v.hits_row >= from && v.unanswered <= ENOUGH && v.guard <= 0.0 && (!v.tired || v.hits_row >= 4) {
                let sure = v.hits_row >= 4;
                if sure || roll < style.guard + more {
                    v.hits_row = 0;
                    v.stun = 0.0;
                    v.guard = 0.7 + 0.5 * roll;
                    v.counter = true;
                    out.push(Event::Guard(on));
                }
            }
            if v.last_stand.is_none() && v.hp < v.max * 0.22 {
                v.last_stand = Some(7.0);
                v.tank = v.tank.max(60.0);
                v.tired = false;
                out.push(Event::LastStand(on));
            }
        }
    }

    /// A new plan every few seconds. Nobody hides for long: after the cover comes something else.
    fn think(&mut self, dt: f32, s: Side, out: &mut Vec<Event>) {
        let behind = self.points(s.other()) - self.points(s);
        let late = self.round >= self.rules.rounds && self.rules.rounds > 1 && self.clock < 25.0;
        let foe = self.c[s.other().i()];
        let c = self.c[s.i()];
        let Some(style) = c.style else { return };
        let last = c.last_stand.is_some_and(|t| t > 0.0);
        let plan_for = c.plan_for - dt;
        self.c[s.i()].plan_for = plan_for;
        if c.stun > 0.0 || plan_for > 0.0 && !(last && c.plan != Plan::AllIn) {
            return;
        }
        let (me, other, roll) = (c.hp / c.max, foe.hp / foe.max, self.rng.unit());
        let plan = if last || late && behind > 8.0 {
            Plan::AllIn
        } else if c.plan != Plan::Cover && (c.tired || me < 0.5 && other > me + 0.15) && roll < 0.35 + style.guard {
            Plan::Cover
        } else if (other < 0.4 || me > other + 0.2 || foe.tired) && roll < 0.75 {
            Plan::Press
        } else {
            Plan::Box
        };
        let long = if plan == Plan::Cover { 2.6 } else { 3.5 + 2.5 * self.rng.unit() };
        let c = &mut self.c[s.i()];
        c.plan_for = long;
        if plan == Plan::Cover && c.guard <= 0.0 && c.swing.is_none() && c.waiting.is_none() {
            c.guard = 0.7;
            c.counter = true;
        }
        if c.plan != plan {
            c.plan = plan;
            out.push(Event::Plan(s, plan));
        }
    }

    /// Gives orders, rarely, and never into a running swing.
    fn steer(&mut self, dt: f32, look: &Look, s: Side, out: &mut Vec<Event>) {
        if !look.f[s.i()].floored && look.f[s.i()].in_ring {
            self.think(dt, s, out);
        }
        let seen = look.f[s.i()];
        let foe = look.f[s.other().i()];
        let r = self.rng.unit();
        let c = &mut self.c[s.i()];
        c.tank = (c.tank + dt * 3.2).min(100.0);
        c.stun = (c.stun - dt).max(0.0);
        c.steady = (c.steady - dt).max(0.0);
        c.arms = (c.arms - dt).max(0.0);
        c.since_hit += dt;
        if c.since_hit > 1.0 + FLURRY {
            (c.unanswered, c.answers) = (0, 0);
        }
        if let Some(t) = c.turn.as_mut() {
            *t += dt;
            // Only a blow that began under the cover counts.
            let answered = *t > COVER && c.swing.is_some_and(|w| w.done && w.t < *t);
            let coming = c.swing.is_some_and(|w| !w.done);
            if answered || *t > COVER_MOST && !coming {
                out.push(Event::Turn(s, *t, answered));
                c.turn = None;
            }
        }
        let Some(style) = c.style else { return };
        c.since_task += dt;
        if let Some(t) = c.last_stand.as_mut() {
            *t -= dt;
        }
        if !c.tired && c.tank < 12.0 {
            c.tired = true;
            out.push(Event::Tired(s));
        } else if c.tired && c.tank > 45.0 {
            c.tired = false;
        }
        if c.guard > 0.0 {
            c.guard -= dt;
            if c.guard <= 0.0 && c.counter {
                c.counter = false;
                c.next = 0.0;
                c.steady = 1.4;
            }
        }
        if seen.floored || !seen.in_ring {
            c.waiting = None;
            return;
        }
        let pressed = c.unanswered >= ENOUGH;
        // An order nobody followed.
        if c.waiting.is_some_and(|(t, _)| t > if c.turn.is_some() { UNHEARD_COVERED } else if pressed { UNHEARD_PRESSED } else { UNHEARD }) {
            c.waiting = None;
            c.refused += 1;
            c.dry += 1;
            // Every order breaks off what they were about to do by themselves.
            c.next = if c.turn.is_some() { 0.0 } else if pressed { 0.1 } else { 1.5 };
        }
        if c.dry >= 2 && look.dist < CLINCH.0 && c.since_swing > CLINCH.1 && c.since_hit > CLINCH.2 && c.turn.is_none() {
            (c.dry, c.waiting, c.next, c.since_swing, c.since_task) = (0, None, 1.0, 0.0, 0.0);
            out.push(Event::Apart(s));
            return;
        }
        let stale = c.dry >= 3 && c.dry.is_multiple_of(3) || c.since_swing > 6.0;
        let hangs = c.swing.is_some_and(|w| w.hangs());
        if stale && (c.swing.is_none() || hangs) && c.waiting.is_none() && c.since_task >= TASK_GAP {
            c.since_task = 0.0;
            c.next = 0.8;
            out.push(Event::Engage(s));
            if c.thrown == 0 && self.age > 40.0 {
                // Two who both only stood there: nobody's fault, and nobody loses a stake over it.
                let other = &self.c[s.other().i()];
                let end = if other.style.is_some() && other.thrown == 0 { End::NoContest("nobody boxed") } else { End::Win(s.other(), How::Disqualified) };
                self.finish(end, out);
            }
            return;
        }
        if c.stun > 0.0 {
            return;
        }
        // The game shows a flinch for every blow. Whoever has had enough swings right out of it, or quick hands would
        // keep them busy for good.
        let flinches = seen.react && !pressed;
        if pressed {
            c.next = c.next.min(0.15);
        }
        if !hangs && (seen.swing || c.swing.is_some()) || flinches || c.waiting.is_some() || c.guard > 0.0 || foe.floored {
            return;
        }
        c.next -= dt;
        if c.next > 0.0 || look.dist > ORDER_RANGE {
            return;
        }
        let (quick, heavier) = match self.c[s.i()].plan {
            Plan::Box => (1.0, 0.0),
            Plan::Press => (0.9, 0.05),
            Plan::Cover => (1.35, -0.1),
            Plan::AllIn => (1.0, 0.1),
        };
        // Out of the cover it is a quick one.
        let heavy = self.c[s.i()].turn.is_none() && (r < style.heavy + heavier || pressed && self.c[s.i()].answers == 0);
        let mut gap = style.pace[0] + (style.pace[1] - style.pace[0]) * self.rng.unit();
        gap *= quick;
        let c = &mut self.c[s.i()];
        if c.tired {
            gap *= 1.7;
        }
        if c.last_stand.is_some_and(|t| t > 0.0) {
            gap *= 0.6;
        }
        c.next = gap;
        c.waiting = Some((0.0, heavy));
        c.ordered += 1;
        out.push(Event::Strike(s, heavy));
    }

    fn count(&mut self, dt: f32, look: &Look, down: Side, t: f32, will: f32, out: &mut Vec<Event>) {
        let up = down.other();
        self.warned -= dt;
        // Hitting somebody who lies there. Only the player can do that: steered fighters get no order.
        if self.c[up.i()].style.is_none() && self.warned <= 0.0 && look.f[down.i()].lost > 0 && look.dist < 3.2 && look.f[up.i()].swing {
            self.warned = 1.5;
            let c = &mut self.c[up.i()];
            c.fouls += 1;
            let n = c.fouls;
            if n == 2 {
                c.points_off += 15.0;
            }
            out.push(Event::Foul(up, n));
            if n >= 3 {
                self.finish(End::Win(down, How::Disqualified), out);
                return;
            }
        }
        // The count runs once the other one has stepped back; it never waits for long.
        let clear = look.dist > 1.6 || t > 0.0 || self.warned < -3.0 || self.c[down.i()].style.is_none();
        if !clear {
            return;
        }
        let before = (t * COUNT_SPEED) as u32;
        let t = t + dt;
        let n = (t * COUNT_SPEED) as u32;
        if n > before && n as f32 <= COUNT_TO {
            out.push(Event::Count(down, n));
        }
        let d = self.c[down.i()];
        let will = if d.style.is_none() { (will + look.mash as f32 * (0.105 - 0.025 * (d.downs as f32 - 1.0)) - dt * 0.09).clamp(0.0, 1.0) } else { 0.0 };
        self.phase = Phase::Count { down, t, will };
        let gets_up = if d.style.is_none() { will >= 1.0 && t > 1.5 } else { t >= self.get_up_at };
        if gets_up {
            let c = &mut self.c[down.i()];
            c.hp = c.max * if c.downs == 1 { 0.45 } else { 0.32 };
            c.tank = c.tank.max(55.0);
            c.last_stand = None;
            (c.plan, c.plan_for) = (Plan::Box, 2.0);
            c.cold_lock = 1.0;
            out.push(Event::Up(down));
            self.drain_groups();
            self.phase = Phase::Reset(1.6);
        } else if t * COUNT_SPEED >= COUNT_TO {
            self.finish(End::Win(up, if d.style.is_some() { How::Knockout } else { How::CountedOut }), out);
        }
    }

    /// Whether the last swing of this corner came from an order, for the log.
    pub fn swing_was_ordered(&self, s: Side) -> bool {
        self.c[s.i()].swing.is_some_and(|w| w.was_ordered)
    }
}

#[cfg(test)]
#[path = "bout_tests.rs"]
mod tests;
