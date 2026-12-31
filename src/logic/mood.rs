//! How hot the place is. Blows, knockdowns and a close finish heat it up, time cools it down.

/// From here on people get their phones out.
pub const FILMING: f32 = 0.3;
const COOLS: f32 = 0.03;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mood {
    heat: f32,
}

impl Mood {
    pub fn heat(&self) -> f32 {
        self.heat
    }

    fn add(&mut self, much: f32) {
        self.heat = (self.heat + much).clamp(0.0, 1.0);
    }

    pub fn blow(&mut self, took: f32, hard: bool) {
        self.add(took * if hard { 0.012 } else { 0.007 });
    }

    pub fn down(&mut self) {
        self.add(0.45);
    }

    /// `left`: what both have on their bars while they box, 0 to 1.
    pub fn tick(&mut self, dt: f32, left: Option<[f32; 2]>) {
        let close = left.is_some_and(|[a, b]| a.max(b) < 0.5 && (a - b).abs() < 0.2);
        self.add(dt * if close { 0.05 } else { -COOLS });
    }

    /// How many of so many people hold up a phone right now: a sixth, a quarter, and at most a third of them.
    pub fn filming(&self, crowd: usize) -> usize {
        match self.heat {
            h if h < FILMING => 0,
            h if h < 0.5 => (crowd / 6).max(2).min(crowd / 3),
            h if h < 0.75 => (crowd / 4).max(2).min(crowd / 3),
            _ => crowd / 3,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert!(m.filming(14) >= 2, "a close finish is worth it");
    }
}
