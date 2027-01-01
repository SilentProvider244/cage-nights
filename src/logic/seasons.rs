//! What lasts longer than an evening: injuries until somebody sleeps or sees the doctor, seasons of seven fight nights,
//! and the grounds the player picked for a cage of their own.
use super::career::Career;
use super::ring::V3;
use serde::{Deserialize, Serialize};

pub const SEASON: u32 = 7;
pub const MOST_GROUNDS: usize = 6;
/// Share of the bar each step of an injury costs.
const STEP: f32 = 0.08;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Season {
    pub number: u32,
    pub nights: u32,
    pub wins: u32,
    pub losses: u32,
    pub earned: i64,
}

impl Default for Season {
    fn default() -> Self {
        Self { number: 1, nights: 0, wins: 0, losses: 0, earned: 0 }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Ground {
    pub at: V3,
    pub door: f32,
}

/// Two looks at the clock a second apart, in hours: whether somebody slept in between. No clock runs that fast by itself.
pub fn slept(before: i32, now: i32) -> bool {
    (now - before).rem_euclid(24) >= 3
}

impl Career {
    pub fn injury(&self, body: &str) -> u32 {
        self.injuries.get(body).copied().unwrap_or(0).min(2)
    }

    /// A bad beating. Twice is as bad as it gets.
    pub fn injure(&mut self, body: &str) -> u32 {
        let n = (self.injury(body) + 1).min(2);
        self.injuries.insert(body.to_owned(), n);
        n
    }

    pub fn patch_up(&mut self, body: &str) -> bool {
        self.injuries.remove(body).is_some_and(|n| n > 0)
    }

    /// Everybody sleeps when the clock jumps.
    pub fn sleep(&mut self) -> bool {
        self.sore = 0.0;
        let hurt = self.injuries.values().any(|n| *n > 0);
        self.injuries.clear();
        hurt
    }

    pub fn doctor_fee(&self, body: &str) -> i64 {
        [0, 250, 600][self.injury(body) as usize]
    }

    /// Share of the bar the player starts with.
    pub fn fitness(&self, body: &str) -> f32 {
        (1.0 - self.sore - STEP * self.injury(body) as f32).clamp(0.5, 1.0)
    }

    /// A bout of the player's own is over.
    pub fn season_bout(&mut self, won: Option<bool>, earned: i64) {
        self.fought = true;
        let s = &mut self.season;
        match won {
            Some(true) => s.wins += 1,
            Some(false) => s.losses += 1,
            None => {}
        }
        s.earned = s.earned.saturating_add(earned);
    }

    /// The night is over. Gives back the season when it was the last one of it.
    pub fn night_over(&mut self) -> Option<Season> {
        if !std::mem::take(&mut self.fought) {
            return None;
        }
        self.season.nights += 1;
        if self.season.nights < SEASON {
            return None;
        }
        let next = Season { number: self.season.number.saturating_add(1), ..Season::default() };
        let done = std::mem::replace(&mut self.season, next);
        self.last_season = Some(done.clone());
        Some(done)
    }

    pub fn add_ground(&mut self, at: V3, door: f32) -> bool {
        if self.grounds.len() >= MOST_GROUNDS || !at.iter().chain([&door]).all(|v| v.is_finite()) || self.grounds.iter().any(|g| super::ring::flat(g.at, at) < 60.0) {
            return false;
        }
        self.grounds.push(Ground { at, door });
        true
    }

    /// Puts impossible values right.
    pub(super) fn mend_seasons(&mut self) {
        self.injuries.retain(|_, n| *n > 0);
        self.injuries.values_mut().for_each(|n| *n = (*n).min(2));
        self.season.number = self.season.number.max(1);
        self.season.nights = self.season.nights.min(SEASON - 1);
        self.grounds.retain(|g| g.at.iter().chain([&g.door]).all(|v| v.is_finite() && v.abs() < 20_000.0));
        self.grounds.truncate(MOST_GROUNDS);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_injury_lasts_until_sleep_or_doctor() {
        let mut c = Career::default();
        assert_eq!((c.injury("a"), c.doctor_fee("a"), c.fitness("a")), (0, 0, 1.0));
        assert_eq!([c.injure("a"), c.injure("a"), c.injure("a")], [1, 2, 2]);
        assert_eq!((c.injury("b"), c.doctor_fee("a")), (0, 600), "each of the two has their own");
        for _ in 0..1000 {
            c.rest(1.0);
        }
        assert!(c.fitness("a") < 0.9, "time alone does not heal it");
        assert!(c.patch_up("a") && !c.patch_up("a"));
        c.injure("b");
        assert!(c.sleep() && !c.sleep() && c.fitness("b") == 1.0);
        c.sore = 0.2;
        c.injure("a");
        c.injure("a");
        assert!(c.fitness("a") >= 0.5);
    }

    #[test]
    fn only_a_jump_of_the_clock_is_sleep() {
        assert!(!slept(21, 22) && !slept(23, 0) && !slept(5, 5) && !slept(22, 0));
        assert!(slept(22, 6) && slept(23, 7) && slept(12, 20));
    }

    #[test]
    fn seven_nights_with_a_fight_make_a_season() {
        let mut c = Career::default();
        for n in 1..=7 {
            assert_eq!(c.night_over(), None, "a night without a fight does not count");
            c.season_bout(Some(n % 2 == 0), 100);
            c.season_bout(None, 0);
            let done = c.night_over();
            assert_eq!(done.is_some(), n == 7);
            if let Some(s) = done {
                assert_eq!(s, Season { number: 1, nights: 7, wins: 3, losses: 4, earned: 700 });
            }
        }
        assert_eq!((c.season.number, c.season.nights, c.season.wins), (2, 0, 0));
    }

    #[test]
    fn grounds_keep_their_distance() {
        let mut c = Career::default();
        assert!(c.add_ground([0.0; 3], 1.0) && !c.add_ground([10.0, 0.0, 0.0], 1.0) && !c.add_ground([f32::NAN, 500.0, 0.0], 1.0));
        for k in 1..9 {
            c.add_ground([k as f32 * 200.0, 0.0, 0.0], 0.0);
        }
        assert_eq!(c.grounds.len(), MOST_GROUNDS);
    }
}
