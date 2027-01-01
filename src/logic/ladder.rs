//! The way up: on every rung somebody stands in the door, and at the top somebody holds the belt. They are the same people
//! for the whole career, and they come back.
use super::career::{Career, TIERS};
use super::rng::Rng;
use super::roster::fighters;

pub const RUNGS: usize = TIERS.len();
/// Wins needed to leave each rung, the last one against whoever stands in the door.
pub const NEEDED: [u32; 4] = [1, 2, 2, 3];
/// Every so many defences an old acquaintance wants the belt.
const RETURN: u32 = 3;

impl Career {
    /// Picks who stands on which rung, once. Whoever has beaten the player already is the first choice.
    pub fn people_the_ladder(&mut self, rng: &mut Rng) -> bool {
        let known = |id: &String| fighters().iter().any(|f| f.id == *id);
        if self.gates.len() == RUNGS && self.gates.iter().all(known) {
            return false;
        }
        self.gates = (0..RUNGS as u32).map(|r| {
            let here: Vec<_> = fighters().iter().filter(|f| f.rung == r && !f.guest).collect();
            let worst = here.iter().map(|f| self.rival(&f.id)).map(|r| r.beat_player).max().unwrap_or(0);
            let pool: Vec<_> = here.iter().filter(|f| self.rival(&f.id).beat_player == worst).collect();
            pool[rng.below(pool.len())].id.clone()
        }).collect();
        true
    }

    /// Whoever has to be fought next for the way up, or to keep the belt. Nobody: anyone will do.
    pub fn gate(&self) -> Option<&str> {
        if self.gates.len() != RUNGS {
            return None;
        }
        if self.champion {
            let back = (self.defences + 1).is_multiple_of(RETURN);
            return back.then(|| self.gates[RUNGS - 1 - (self.defences / RETURN) as usize % RUNGS].as_str());
        }
        let t = self.tier.min(4) as usize;
        (t == 4 || self.rung_wins + 1 >= NEEDED[t]).then(|| self.gates[t].as_str())
    }

    /// Those the player has not got to yet: they do not turn up as just anybody.
    pub fn still_above(&self) -> &[String] {
        if self.champion || self.gates.len() != RUNGS { &[] } else { &self.gates[self.tier.min(4) as usize..] }
    }

    pub fn is_gate(&self, id: &str) -> bool {
        self.gate() == Some(id)
    }

    /// Wins against anybody until the door is open.
    pub fn wins_to_gate(&self) -> u32 {
        if self.champion || self.tier >= 4 { 0 } else { (NEEDED[self.tier as usize] - 1).saturating_sub(self.rung_wins) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::career::Progress;

    fn fresh(seed: u64) -> Career {
        let mut c = Career::default();
        assert!(c.people_the_ladder(&mut Rng::new(seed)) && !c.people_the_ladder(&mut Rng::new(seed + 1)));
        c
    }

    #[test]
    fn everybody_has_a_rung_of_their_own() {
        let mut seen = std::collections::BTreeSet::new();
        for seed in 0..60 {
            let c = fresh(seed);
            for (r, id) in c.gates.iter().enumerate() {
                assert_eq!(fighters().iter().find(|f| f.id == *id).unwrap().rung, r as u32);
            }
            seen.insert(c.gates.clone());
        }
        assert!(seen.len() > 30, "always the same people");
        let mut c = Career::default();
        c.rivals.entry("cruz".into()).or_default().beat_player = 3;
        c.people_the_ladder(&mut Rng::new(3));
        assert_eq!(c.gates[4], "cruz", "somebody with a story comes first");
    }

    #[test]
    fn nobody_gets_past_the_door_without_a_fight() {
        let mut c = fresh(7);
        let g = c.gates.clone();
        assert_eq!(c.gate(), Some(g[0].as_str()));
        // Somebody else stepped in: a win, but no step up.
        assert_eq!(c.main_event("else", Some(true), false), Progress::Same);
        assert_eq!((c.tier, c.gate()), (0, Some(g[0].as_str())));
        assert_eq!(c.main_event(&g[0], Some(true), false), Progress::Rung);
        assert_eq!((c.gate(), c.wins_to_gate()), (None, 1));
        assert!(c.still_above().contains(&g[1]) && !c.still_above().contains(&g[0]));
        assert_eq!(c.main_event("x", Some(true), false), Progress::Same);
        assert!(c.is_gate(&g[1]));
        // Lost at the door: one more win, then another try.
        assert_eq!(c.main_event(&g[1], Some(false), true), Progress::Same);
        assert_eq!((c.gate(), c.wins_to_gate()), (None, 1));
        c.main_event("x", Some(true), false);
        assert_eq!(c.main_event(&g[1], Some(true), false), Progress::Rung);
    }

    #[test]
    fn the_belt_goes_to_whoever_wins_it() {
        let mut c = fresh(9);
        c.tier = 4;
        let first = c.gates[4].clone();
        assert!(c.is_gate(&first));
        assert_eq!(c.main_event("else", Some(true), false), Progress::Same, "only the holder can lose it");
        assert_eq!(c.main_event(&first, Some(true), false), Progress::Belt);
        assert_eq!(c.gate(), None);
        c.main_event("a", Some(true), false);
        c.main_event("b", Some(true), false);
        assert_eq!(c.gate(), Some(first.as_str()), "the old champion is back");
        c.main_event(&first, Some(true), false);
        // Lost to somebody: that one has to be beaten to get it back.
        assert_eq!(c.main_event("new", Some(false), false), Progress::LostBelt);
        assert_eq!((c.gate(), c.tier), (Some("new"), 4));
        assert_eq!(c.main_event("new", Some(true), false), Progress::Belt);
    }
}
