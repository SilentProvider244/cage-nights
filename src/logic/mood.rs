//! How hot the place is. Blows, knockdowns and a close finish heat it up, time cools it down.

/// From here on people get their phones out.
pub const FILMING: f32 = 0.3;
const COOLS: f32 = 0.03;
/// So long they wait for a blow.
const DULL: f32 = 11.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mood {
    heat: f32,
    /// Seconds without a blow that did anything.
    dull: f32,
}

impl Mood {
    pub fn heat(&self) -> f32 {
        self.heat
    }

    fn add(&mut self, much: f32) {
        self.heat = (self.heat + much).clamp(0.0, 1.0);
    }

    pub fn blow(&mut self, took: f32, hard: bool) {
        self.dull = 0.0;
        self.add(took * if hard { 0.012 } else { 0.007 });
    }

    pub fn down(&mut self) {
        self.dull = 0.0;
        self.add(0.45);
    }

    /// `left`: what both have on their bars while they box, 0 to 1.
    pub fn tick(&mut self, dt: f32, left: Option<[f32; 2]>) {
        let close = left.is_some_and(|[a, b]| a.max(b) < 0.5 && (a - b).abs() < 0.2);
        self.add(dt * if close { 0.05 } else { -COOLS });
        self.dull = if left.is_some() { self.dull + dt } else { 0.0 };
    }

    /// Nothing has happened for too long. True once, and again when it stays that way.
    pub fn bored(&mut self) -> bool {
        let yes = self.dull > DULL;
        if yes {
            self.dull = 0.0;
            self.heat = 0.0;
        }
        yes
    }

    /// How many of so many people hold up a phone right now: a sixth, a quarter, and at most a third of them, but never more
    /// than four. Ten of them cost three pictures a second where the game has thirty-five.
    pub fn filming(&self, crowd: usize) -> usize {
        let n = match self.heat {
            h if h < FILMING => 0,
            h if h < 0.5 => (crowd / 6).max(2).min(crowd / 3),
            h if h < 0.75 => (crowd / 4).max(2).min(crowd / 3),
            _ => crowd / 3,
        };
        n.min(4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_likes_to_wait() {
        let mut m = Mood::default();
        let mut n = 0;
        for k in 0..60 {
            m.tick(1.0, Some([0.9, 0.9]));
            if k < 20 {
                m.blow(5.0, false);
            }
            n += m.bored() as u32;
        }
        assert!((2..=4).contains(&n), "{n}");
        for _ in 0..60 {
            m.tick(1.0, None);
            assert!(!m.bored(), "between the rounds nobody has to box");
        }
    }

    #[test]
    fn heats_up_for_a_reason_and_cools_down() {
        let mut m = Mood::default();
        for _ in 0..60 {
            m.tick(1.0, Some([0.9, 0.9]));
        }
        assert_eq!((m.heat(), m.filming(14)), (0.0, 0));
        m.blow(6.0, false);
        assert_eq!(m.filming(14), 0, "one punch is nothing to film");
        m.down();
        assert_eq!(m.filming(14), 2);
        m.down();
        m.down();
        assert_eq!((m.heat(), m.filming(14), m.filming(5), m.filming(0)), (1.0, 4, 1, 0));
        for _ in 0..40 {
            m.tick(1.0, None);
        }
        assert_eq!((m.heat(), m.filming(14)), (0.0, 0));
        for _ in 0..12 {
            m.tick(1.0, Some([0.3, 0.4]));
        }
        assert!(m.filming(14) >= 2 && m.filming(30) <= 4, "a close finish is worth it");
    }
}
