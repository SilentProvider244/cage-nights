//! Tells other mods that the player is in a fight here, so nobody takes a punch in the cage for a crime.
pub const ON: &str = r#"{"name":"cage_nights:state","payload":{"on":true}}"#;
pub const OFF: &str = r#"{"name":"cage_nights:state","payload":{"on":false}}"#;
/// Said again this often while it goes on. Who listens gives up by themselves after three times that.
const AGAIN: f64 = 2.0;
/// No script tick for this long: paused, loading or stopped, and no fight.
const SILENT: f64 = 1.0;

#[derive(Default)]
pub struct Word {
    pub on: bool,
    since: f64,
    ticks: u64,
    still: f64,
}

impl Word {
    /// What is to be said now, if anything. `ticks` counts the script ticks so far.
    pub fn next(&mut self, fights: bool, ticks: u64, dt: f64) -> Option<&'static str> {
        let dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        self.still = if ticks == self.ticks { self.still + dt } else { 0.0 };
        self.ticks = ticks;
        self.since += dt;
        let on = fights && self.still < SILENT;
        if on == self.on && !(on && self.since >= AGAIN) {
            return None;
        }
        (self.on, self.since) = (on, 0.0);
        Some(if on { ON } else { OFF })
    }

    /// The mod goes: the last word, if there is one to take back.
    pub fn end(&mut self) -> Option<&'static str> {
        std::mem::take(&mut self.on).then_some(OFF)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_it_while_it_lasts() {
        for s in [ON, OFF] {
            let v: serde_json::Value = serde_json::from_str(s).unwrap();
            assert!(v["name"] == "cage_nights:state" && v["payload"]["on"].is_boolean());
        }
        let (mut w, mut n) = (Word::default(), 0u64);
        let mut go = |w: &mut Word, fights: bool, ticking: bool, seconds: f64| {
            let mut said = Vec::new();
            for _ in 0..(seconds * 20.0) as u32 {
                n += ticking as u64;
                said.extend(w.next(fights, n, 0.05));
            }
            said
        };
        assert!(go(&mut w, false, true, 5.0).is_empty());
        let on = go(&mut w, true, true, 9.0);
        assert!(on.len() == 5 && on.iter().all(|s| *s == ON), "{on:?}");
        assert_eq!(go(&mut w, false, true, 5.0), [OFF]);
        // Another save is loaded in the middle of it: the script stands still and says nothing any more.
        assert_eq!(go(&mut w, true, true, 0.5), [ON]);
        assert_eq!(go(&mut w, true, false, 8.0), [OFF]);
        assert_eq!(go(&mut w, true, true, 0.5), [ON]);
        assert_eq!((w.end(), w.end()), (Some(OFF), None));
    }
}
