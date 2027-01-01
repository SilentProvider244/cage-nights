//! When Crane writes, and why. Only when there is something to come for: never every night.
use super::career::Career;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    /// Nobody has been to the cage yet.
    First,
    /// The next win brings the belt.
    Belt,
    /// The player holds it, and somebody wants it.
    Defend,
    /// This one is ahead of the player.
    Grudge(String),
    /// The player stands higher than at the last message.
    Rung,
    /// Seven fight nights are over.
    Season,
    /// The one in the door to the next rung is ready.
    Gate,
    Card,
}

impl Career {
    /// Who has beaten the player more often than the other way round, the worst of them first.
    fn grudge(&self) -> Option<&str> {
        self.rivals.iter().filter(|(_, r)| r.beat_player > r.lost_to_player)
            .max_by_key(|(_, r)| (r.beat_player - r.lost_to_player, r.beat_player)).map(|(id, _)| id.as_str())
    }

    /// The cages open. Counts the evening and tells whether it is worth a message.
    pub fn opening(&mut self) -> Option<Why> {
        self.quiet_nights = self.quiet_nights.saturating_add(1).min(99);
        let quiet = self.quiet_nights;
        if self.texts == 0 && self.nights + self.wins + self.losses + self.draws == 0 {
            return Some(Why::First);
        }
        // Still the first message, and nobody came: once more after a while.
        if self.nights == 0 && self.wins + self.losses + self.draws == 0 {
            return (quiet >= 5).then_some(Why::First);
        }
        if self.season_news && self.last_season.is_some() && quiet >= 2 {
            return Some(Why::Season);
        }
        if !self.champion && self.tier > self.told_tier && quiet >= 2 && self.tier < 4 {
            return Some(Why::Rung);
        }
        if quiet < 2 {
            return None;
        }
        if !self.champion && self.tier == 4 {
            return Some(Why::Belt);
        }
        if let Some(id) = self.grudge() {
            return Some(Why::Grudge(id.to_owned()));
        }
        if !self.champion && self.gate().is_some() {
            return Some(Why::Gate);
        }
        if quiet < 3 {
            return None;
        }
        Some(if self.champion { Why::Defend } else { Why::Card })
    }

    /// The message is out.
    pub fn texted(&mut self) {
        self.texts = self.texts.saturating_add(1);
        self.quiet_nights = 0;
        self.told_tier = self.tier;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::career::Rival;

    fn known() -> Career {
        Career { nights: 4, wins: 3, losses: 1, texts: 1, quiet_nights: 0, ..Career::default() }
    }

    /// The reasons of so many evenings in a row, with every message sent.
    fn evenings(c: &mut Career, n: usize) -> Vec<Option<Why>> {
        (0..n).map(|_| {
            let why = c.opening();
            if why.is_some() {
                c.texted();
            }
            why
        }).collect()
    }

    #[test]
    fn a_stranger_hears_of_it_at_once_and_is_not_pestered() {
        let all = evenings(&mut Career::default(), 11);
        assert_eq!(all[0], Some(Why::First));
        assert_eq!(all.iter().flatten().count(), 3, "{all:?}");
    }

    #[test]
    fn never_two_evenings_in_a_row() {
        let grudge = |mut c: Career| {
            c.rivals.insert("x".into(), Rival { beat_player: 2, lost_to_player: 1, refused: 0 });
            c
        };
        for mut c in [known(), Career { tier: 4, ..known() }, Career { tier: 4, champion: true, ..known() }, grudge(known()), grudge(Career { tier: 4, ..known() })] {
            let all = evenings(&mut c, 30);
            assert!(all.windows(2).all(|w| w[0].is_none() || w[1].is_none()), "{all:?}");
            assert!((9..=15).contains(&all.iter().flatten().count()), "{all:?}");
        }
    }

    #[test]
    fn the_best_reason_wins() {
        let mut c = Career { quiet_nights: 9, ..known() };
        assert_eq!(c.opening(), Some(Why::Card));
        c.rivals.insert("even".into(), Rival { beat_player: 3, lost_to_player: 3, refused: 0 });
        assert_eq!(c.opening(), Some(Why::Card), "even is no grudge");
        c.rivals.insert("one".into(), Rival { beat_player: 1, lost_to_player: 0, refused: 0 });
        c.rivals.insert("two".into(), Rival { beat_player: 4, lost_to_player: 1, refused: 0 });
        assert_eq!(c.opening(), Some(Why::Grudge("two".into())));
        c.tier = 2;
        assert_eq!(c.opening(), Some(Why::Rung));
        c.texted();
        c.quiet_nights = 9;
        assert_eq!(c.opening(), Some(Why::Grudge("two".into())), "the new rung was told");
        c.tier = 4;
        assert_eq!(c.opening(), Some(Why::Belt));
        c.champion = true;
        c.rivals.clear();
        assert_eq!(c.opening(), Some(Why::Defend));
    }

    /// Somebody who played before there were messages gets one on the first evening, not a greeting for strangers.
    #[test]
    fn an_old_save_is_no_stranger() {
        let mut c: Career = serde_json::from_str(r#"{"version":2,"nights":9,"wins":7,"losses":2,"tier":3}"#).unwrap();
        assert!(matches!(c.opening(), Some(Why::Rung)));
    }
}
