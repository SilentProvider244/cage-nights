//! The top comes off for a fight and is put back afterwards. Only with the game's own commands, only on a man, and only
//! when everything he wears could be put aside before.
use crate::game::{Game, Handle, joaat};

/// What lies over the chest, from the outside in. Every one of them exists three times in the game.
const TOPS: [&str; 9] = ["coats", "jackets", "vests", "gilets", "hoodies", "sweatshirts", "shirts", "tshirts", "tanktops"];

fn is_top(kind: u32) -> bool {
    ["", "alt", "proxy"].into_iter().any(|k| TOPS.iter().any(|t| joaat(&format!("{k}{t}")) == kind))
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
        let Some(copy) = game.clothes_aside(h) else { return "shirt: the clothes could not be put aside, it stays on".into() };
        let all = game.pieces(copy);
        let on: Vec<u32> = all.iter().filter(|p| is_top(p.1)).map(|p| p.0).collect();
        if on.is_empty() {
            self.old.push((copy, KEEP));
            return format!("shirt: nothing to take off among {} pieces: {}", all.len(), all.iter().map(|p| format!("{:08X}", p.1)).collect::<Vec<_>>().join(" "));
        }
        for kit in &on {
            game.strip(h, *kit);
        }
        self.off = Some((h, copy));
        format!("shirt: off, {} of {} pieces", on.len(), all.len())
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
