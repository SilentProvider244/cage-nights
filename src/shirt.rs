//! The top comes off for a fight and is put back afterwards. Only with the game's own commands, only on a man, and only
//! when everything he wears could be put aside before.
use crate::game::{Game, Handle};

/// What lies over the chest, from the outside in. Every one of them exists three times in the game.
const TOPS: [&str; 9] = ["coats", "jackets", "vests", "gilets", "hoodies", "sweatshirts", "shirts", "tshirts", "tanktops"];
/// Asked only to tell in the log what the game does answer.
const OTHERS: [&str; 7] = ["basetops", "bodyuppers", "pants", "shorts", "shoes", "hats", "heads"];

fn tops() -> impl Iterator<Item = String> {
    ["", "alt", "proxy"].into_iter().flat_map(|k| TOPS.map(|t| format!("{k}{t}")))
}
/// The game drops what it is putting on when the copy goes away at once.
const KEEP: f32 = 3.0;

#[derive(Default)]
pub struct Shirt {
    /// Whose clothes are put aside, and where.
    off: Option<(Handle, u32)>,
    /// Copies that are not needed any more, and for how long they still stay.
    old: Vec<(u32, f32)>,
}

impl Shirt {
    pub fn is_off(&self) -> bool {
        self.off.is_some()
    }

    /// Takes off whatever he has on top. Gives back a line for the log.
    pub fn take_off(&mut self, game: &mut Game, h: Handle) -> String {
        if self.off.is_some() {
            return "shirt: off already".into();
        }
        if !game.is_man(h) {
            return "shirt: stays on".into();
        }
        let on: Vec<u32> = tops().filter_map(|s| game.worn(h, &s)).collect();
        if on.is_empty() {
            let others: Vec<&str> = OTHERS.into_iter().filter(|s| game.worn(h, s).is_some()).collect();
            return format!("shirt: nothing to take off, there is {others:?}");
        }
        let Some(copy) = game.clothes_aside(h) else { return "shirt: the clothes could not be put aside, it stays on".into() };
        for kit in &on {
            game.strip(h, *kit);
        }
        self.off = Some((h, copy));
        let left = tops().filter(|s| game.worn(h, s).is_some()).count();
        format!("shirt: off, {} pieces, {left} left", on.len())
    }

    pub fn put_on(&mut self, game: &mut Game) -> Option<String> {
        let (h, copy) = self.off.take()?;
        let done = game.exists(h) && game.dress(h, copy);
        self.old.push((copy, KEEP));
        Some(format!("shirt: back on: {done}"))
    }

    pub fn tick(&mut self, game: &mut Game, dt: f32) {
        self.old.retain_mut(|(copy, left)| {
            *left -= dt;
            if *left <= 0.0 {
                game.clothes_away(*copy);
            }
            *left > 0.0
        });
    }
}
