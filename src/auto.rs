//! Only in the test build (`--features auto`), never in a release: plays what a player would do at the cage, step by step
//! from a plan, and writes down how it went. It presses the same buttons and goes through the same menus.
use super::*;
use crate::game::Handle;

/// What is to be done, one after the other. Given when it is built: CAGE_PLAN="main four doctor".
const PLAN: Option<&str> = option_env!("CAGE_PLAN");
/// So long one of them may take at most.
const PATIENCE: f32 = 230.0;

pub struct Auto {
    todo: Vec<&'static str>,
    now: Option<&'static str>,
    t: f32,
    /// Until the next button, the next step, the next punch.
    button: f32,
    step: f32,
    punch: f32,
    cash: Option<i64>,
    begun: bool,
    /// Blows that took something off a bar since the fight began, and how long it goes on.
    felt: u32,
    fights: f32,
    helped: u32,
    dry: f32,
    drawn: u32,
    /// For measuring: the cage stays away for now, when the last frame was, and how long each of them took.
    pub no_cage: bool,
    /// The two strangers come from the same kind of firm.
    pub firm: bool,
    /// The camera in front of Crane.
    cam: Option<u32>,
    /// Moves that may be a block, the ones seen, and where the search is.
    list: Vec<u32>,
    seen: Vec<u32>,
    look: usize,
    frame: Option<std::time::Instant>,
    frames: Vec<f32>,
    running: bool,
    part: f32,
    near: f32,
    reacts: f32,
    starts: u32,
    far: bool,
    turn: bool,
    /// Which button hits, and whether the game showed a blow for it.
    key: usize,
    hits: [u32; 3],
    walked: bool,
    said: bool,
    /// Where level ground was looked for last, what is still to be tried there, and the best so far.
    seen_at: Option<V3>,
    spots: Vec<V3>,
    best: Option<(f32, V3)>,
}

impl Default for Auto {
    fn default() -> Self {
        Self {
            todo: PLAN.unwrap_or("main").split_whitespace().rev().collect(), now: None, t: 0.0, button: 0.0, step: 0.0, punch: 0.0, cash: None, begun: false, felt: 0, fights: 0.0, helped: 0, dry: 0.0, drawn: 0, no_cage: matches!(PLAN, Some("bench" | "crowd")), frame: None, frames: Vec::new(), running: false, part: 0.0, near: 0.0, reacts: 0.0, starts: 0, far: false, turn: false, key: 0, hits: [0; 3],
            walked: false, firm: false, cam: None, list: Vec::new(), seen: Vec::new(), look: 0, said: false, seen_at: None, spots: Vec::new(), best: None,
        }
    }
}

impl Show {
    fn test(&mut self, text: String) {
        self.log.push(format!("[TEST] {text}"));
    }

    pub fn auto(&mut self, dt: f32, input: &mut Input, set: &mut Settings) {
        let Some(me) = self.game.player() else { return };
        if self.game.covered() || self.game.loading() || self.held {
            return;
        }
        (set.cars, set.camera) = (true, true);
        if option_env!("CAGE_FPS").is_some() {
            self.stage.try_old = option_env!("CAGE_FPS") == Some("alt");
            let ms = self.auto.frame.replace(std::time::Instant::now()).map_or(0.0, |t| t.elapsed().as_secs_f32() * 1000.0);
            self.auto.frames.push(ms);
            if self.auto.frames.iter().sum::<f32>() > 2000.0 {
                let mut a = std::mem::take(&mut self.auto);
                let what = format!("{:?}", self.mode);
                self.measured(&mut a, &format!("Kampf {} {}", option_env!("CAGE_FPS").unwrap_or(""), what.chars().take_while(|c| c.is_alphanumeric()).collect::<String>()));
                self.auto = a;
            }
        }
        if matches!(PLAN, Some("compare" | "flinch" | "answer" | "firm block")) {
            // Has to last.
            set.hurt = 0.3;
        }
        let mut a = std::mem::take(&mut self.auto);
        if PLAN == Some("scout") {
            set.any_hour = true;
            self.scout(&mut a, me, dt);
            self.auto = a;
            return;
        }
        if PLAN == Some("crowd") {
            set.cars = false;
            self.bench_crowd(&mut a);
            self.auto = a;
            return;
        }
        if PLAN == Some("bench") {
            set.cars = false;
            self.bench(&mut a);
            self.auto = a;
            return;
        }
        if a.now.is_none() && matches!(self.mode, Mode::Menu(_)) {
            a.button -= dt;
            if a.button <= 0.0 {
                a.button = 1.0;
                input.presses.push(Press::Back);
            }
            self.auto = a;
            return;
        }
        if a.now.is_none() {
            // Everything happens at a cage that is open.
            a.now = if self.mode == Mode::Open || self.side || matches!(a.todo.last(), Some(&"gun" | &"fists")) { a.todo.pop() } else { None };
            if let Some(what) = a.now {
                (a.t, a.begun, a.felt, a.fights, a.helped, a.walked) = (0.0, false, 0, 0.0, 0, false);
                // The save of the test may be broke, and the entry has to be paid.
                if self.game.cash().is_some_and(|c| c < 5000) {
                    self.game.move_cash(5000);
                }
                a.cash = self.game.cash();
                self.test(format!("Schritt {what}, {:?} in der Tasche, {:?}", a.cash, self.stage.count()));
                (a.step, a.drawn, a.key, a.hits) = (0.0, 0, 0, [0; 3]);
                if what == "doctor" {
                    let body = self.me();
                    self.career.injure(&body);
                    self.limp_check = 0.0;
                }
            } else if a.todo.is_empty() && !std::mem::replace(&mut a.said, true) {
                self.test(format!("FERTIG, {}", self.commands()));
            }
            self.auto = a;
            return;
        }
        let what = a.now.unwrap_or("");
        set.shirt_off = what == "shirt";
        a.t += dt;
        a.button -= dt;
        let busy = !matches!(self.mode, Mode::Open | Mode::Idle) && !self.side;
        if what == "firm" {
            a.firm = true;
            self.side_wait = self.side_wait.min(1.0);
            // His face for the phone: with him, and the same place without him, to cut him out.
            if let Some(h) = self.stage.crane_himself() && a.t < 14.0 {
                let at = self.game.position(h).unwrap_or_default();
                let way = self.game.heading(h);
                let head = [at[0], at[1], at[2] + 0.66];
                let from = [at[0] - way.sin() * 0.95, at[1] + way.cos() * 0.95, at[2] + 0.70];
                match a.cam {
                    None if a.t > 1.0 => {
                        a.cam = self.game.camera(from, head, 30.0);
                        self.test(format!("Porträt: Kamera {:?}", a.cam));
                    }
                    Some(id) if a.t > 13.0 => {
                        self.game.end_camera(id);
                        self.game.unhide(h);
                        (a.cam, a.t) = (None, 14.0);
                    }
                    Some(_) if a.t > 7.0 => self.game.hide(h),
                    _ => {}
                }
                if a.cam.is_some() {
                    self.game.shine([from[0], from[1], from[2] + 0.4], 4.0, 6.0);
                }
            }
            // Four men at the fence, the same way, for Marlow in Home Invasions.
            if (14.0..30.5).contains(&a.t) {
                let k = ((a.t - 14.0) / 4.0) as usize;
                let men = self.stage.men(&mut self.game);
                if let Some(h) = men.get(k * men.len() / 4).copied().filter(|_| k < 4) {
                    let at = self.game.position(h).unwrap_or_default();
                    let way = self.game.heading(h);
                    let (head, from) = ([at[0], at[1], at[2] + 0.66], [at[0] - way.sin() * 0.95, at[1] + way.cos() * 0.95, at[2] + 0.70]);
                    match a.cam {
                        None => a.cam = self.game.camera(from, head, 30.0),
                        Some(id) => self.game.aim_camera(id, from, head),
                    }
                    self.game.shine([from[0], from[1], from[2] + 0.4], 4.0, 6.0);
                    if a.near != k as f32 + 1.0 {
                        a.near = k as f32 + 1.0;
                        let model = self.game.model(h);
                        self.test(format!("Porträt Mann {}: Figur {model:016X}", k + 1));
                    }
                } else if let Some(id) = a.cam.take() {
                    self.game.end_camera(id);
                }
            } else if a.t > 30.5 && let Some(id) = a.cam.take() {
                self.game.end_camera(id);
            }
            // Three kinds of light while the player stands outside.
            let light = [None, Some([3.6, 22.0, 400.0, 11.0, 600.0]), Some([3.6, 24.0, 600.0, 10.0, 400.0])][((a.t - 30.5) / 7.0).clamp(0.0, 2.0) as usize];
            if self.stage.try_light != light {
                self.stage.try_light = light;
                self.test(format!("Licht {light:?}"));
            }
            let swings = self.bout.as_ref().filter(|b| self.side && b.age > 12.0).map(|b| [b.c[0].thrown, b.c[1].thrown]);
            if swings.is_some() || a.t > 60.0 {
                self.test(format!("Gleiche Firma nach 12 s: Schläge {swings:?}"));
                self.finish("measured");
                (a.firm, a.now, self.side_wait, self.stage.try_light) = (false, None, 99.0, None);
            }
            self.auto = a;
            return;
        }
        if what == "fists" {
            if self.auto_fists(&mut a, me, dt) {
                a.now = None;
            }
            self.auto = a;
            return;
        }
        if what == "gun" {
            if self.auto_gun(&mut a, me, dt) {
                self.game.stop_tasks(me);
                a.now = None;
            }
            self.auto = a;
            return;
        }
        a.begun |= matches!(self.mode, Mode::Fight | Mode::Four | Mode::Raid { .. }) && !self.side;
        // Over when the cage stands open again, or the money changed hands at the doctor's.
        let over = if what == "doctor" { self.career.injury(&self.me()) == 0 } else { a.begun && !busy };
        if over || a.t > PATIENCE || !a.begun && what != "doctor" && a.t > 45.0 {
            let now = self.game.cash();
            let result = if over { "OK" } else { "FEHLER, Zeit um" };
            self.test(format!("{result} {what}: {:.0} s, Geld {:?} -> {now:?}, geschuldet {}, Treffer {}, davon nachgeholfen {}, Ende {:?}, Modus {:?}", a.t, a.cash, self.career.owed, a.felt, a.helped, self.last_end, self.mode));
            self.game.stop_tasks(me);
            a.now = None;
            self.auto = a;
            return;
        }
        if a.button <= 0.0 {
            let press = self.auto_button(what);
            if let Some(p) = press {
                input.presses.push(p);
                a.button = 0.9;
            }
        }
        if what == "raid" && self.mode == Mode::Fight && self.raid.is_none() && a.fights < 1.0 {
            (self.raid, self.tonight) = (Some(6.0), 50);
        }
        if (a.t / 10.0) as u32 != ((a.t - dt) / 10.0) as u32 {
            let at = self.game.position(me);
            let far = at.zip(self.stage.ring).map(|(p, r)| flat(p, r.centre));
            self.test(format!("{what} {:.0} s: {:?}, Figur {at:.1?}, {far:.1?} m von der Mitte, wartet auf {:?}", a.t, self.mode, self.hud.wants));
        }
        match self.mode {
            Mode::WalkIn { .. } if !self.side => self.auto_walk(&mut a, me, dt),
            Mode::Fight | Mode::Four if !self.side => self.auto_fight(&mut a, me, what, dt, input),
            Mode::Raid { .. } => {
                a.step -= dt;
                if a.step <= 0.0 && let (Some(r), Some(at)) = (self.stage.ring, self.game.position(me)) {
                    a.step = 2.0;
                    // Through the door first, then away.
                    let to = if r.inside(at, 0.0) { r.at(r.door, r.inner + 2.0) } else { r.at(r.door, flat(at, r.centre) + 15.0) };
                    self.game.walk(me, [to[0], to[1], to[2] + 1.0], 3.0, 4000);
                }
            }
            // Back to Crane, out of the cage and around it.
            Mode::Open | Mode::CallIn { .. } | Mode::WalkIn { .. } | Mode::Intro { .. } | Mode::Fight | Mode::Ready { .. } if self.hud.menu.is_none() && (self.mode == Mode::Open || self.side) => self.auto_back(&mut a, me, dt),
            _ => {}
        }
        self.auto = a;
    }

    fn auto_back(&mut self, a: &mut Auto, me: Handle, dt: f32) {
        a.step -= dt;
        if a.step > 0.0 || self.hud.wants != Wants::Nothing {
            return;
        }
        a.step = 1.2;
        let (Some(r), Some(at)) = (self.stage.ring, self.game.position(me)) else { return };
        let Some(goal) = self.stage.crane(&mut self.game).or(self.venue.map(|i| self.places[i].host.0)) else { return };
        // Two steps from him, towards the spot in front of the door.
        let door = r.at(r.door, r.inner + 4.1);
        let d = flat(goal, door).max(0.1);
        let goal = [goal[0] + (door[0] - goal[0]) / d * 2.0, goal[1] + (door[1] - goal[1]) / d * 2.0, at[2]];
        let front = r.at(r.door, r.inner + 4.1);
        let to = if r.inside(at, 0.0) {
            if flat(at, r.at(r.door, r.inner - 1.0)) < 0.9 { front } else { r.at(r.door, r.inner - 1.0) }
        } else if flat(at, front) < 2.0 || flat(at, goal) < 2.0 {
            goal
        } else {
            front
        };
        self.game.walk(me, [to[0], to[1], to[2] + 1.0], 1.6, 3000);
    }

    /// Wherever the player is put: looks for the most level ground around, puts a cage there, and writes it down.
    fn scout(&mut self, a: &mut Auto, me: Handle, dt: f32) {
        let Some(at) = self.game.position(me) else { return };
        if a.seen_at.is_none_or(|p| flat(p, at) > 150.0) {
            a.seen_at = Some(at);
            a.step = 5.0;
            (a.spots, a.best) = (Vec::new(), None);
            for x in -12..=12 {
                for y in -12..=12 {
                    let p = [at[0] + x as f32 * 4.0, at[1] + y as f32 * 4.0, at[2]];
                    if flat(p, at) > 10.0 {
                        a.spots.push(p);
                    }
                }
            }
            // The near ones first.
            a.spots.sort_by(|p, q| flat(*q, at).total_cmp(&flat(*p, at)));
            let inside = self.game.indoors(me);
            self.test(format!("Messung bei {:.1} {:.1} {:.1}, drinnen {inside}", at[0], at[1], at[2]));
            return;
        }
        a.step -= dt;
        if a.step > 0.0 || a.spots.is_empty() {
            return;
        }
        for _ in 0..4 {
            let Some(p) = a.spots.pop() else { break };
            let Some(z) = self.level([p[0], p[1], p[2]]) else { continue };
            let c = [p[0], p[1], z];
            let ring = Ring { centre: c, inner: 8.0, door: 0.0 };
            // How level it is as far out as people stand.
            let rim: Vec<_> = (0..12).map(|k| ring.at(k as f32 * 0.5236, 8.0)).map(|q| self.game.ground([q[0], q[1], z + 1.5])).collect();
            let good = rim.iter().flatten().filter(|h| (**h - z).abs() < 0.5).count();
            let road = self.game.on_road(c);
            // Something above it, higher than the fence: a hall.
            let roof = self.game.ground([c[0], c[1], z + 22.0]).filter(|h| *h > z + 6.5);
            let worth = good as f32 - if road { 6.0 } else { 0.0 } - flat(c, at) * 0.05 + if roof.is_some() { 12.0 } else { 0.0 };
            if a.best.is_none_or(|b| worth > b.0) {
                a.best = Some((worth, c));
                let free: Vec<u32> = rim.iter().enumerate().filter(|(_, h)| h.is_some_and(|h| (h - z).abs() < 0.5)).map(|(k, _)| k as u32 * 30).collect();
                self.test(format!("Boden {:.2} {:.2} {:.2}: Rand frei {good}/12 {free:?}, Strasse {road}, Dach {roof:.1?}", c[0], c[1], c[2]));
            }
        }
        if a.spots.is_empty() {
            match a.best {
                Some((w, c)) if w > 2.0 => {
                    self.test(format!("OK Platz {:.2} {:.2} {:.2}, Wert {w:.1}: der Kaefig kommt", c[0], c[1], c[2]));
                    self.ready = Some(c);
                }
                b => self.test(format!("kein Platz hier, bester {b:?}")),
            }
        }
    }

    /// Comes with a gun in the hand, like somebody who just walks up. Far away nobody takes it, at the cage the mod has to.
    fn auto_gun(&mut self, a: &mut Auto, me: Handle, dt: f32) -> bool {
        let armed = self.game.armed(me);
        a.step -= dt;
        if !self.caged && a.drawn == 0 {
            if armed {
                a.drawn = 1;
                self.test("weit weg bewaffnet: true".into());
            } else if a.step <= 0.0 {
                // One way after the other: the button, then the best gun.
                a.key += 1;
                a.step = 2.5;
                let gun = self.game.best_gun(me);
                if a.key % 2 == 0 {
                    self.game.draw_gun(me, gun);
                }
                self.test(format!("zieht, Weg {}, beste Waffe {gun:08X}", a.key % 2));
            } else if a.step > 2.3 && a.key % 2 == 1 {
                self.game.press("INPUT_TOGGLE_HOLSTER");
            }
        }
        if !self.caged {
            a.punch = 0.0;
            return a.t > 120.0;
        }
        a.punch += dt;
        if a.punch < 5.0 {
            return false;
        }
        self.test(format!("{} gun: am Käfig nach 5 s bewaffnet {armed}", if a.drawn == 0 { "OFFEN, nie bewaffnet," } else if armed { "FEHLER" } else { "OK" }));
        true
    }

    /// Away from any cage: how often a button becomes a blow, with empty hands and after every way to put a gun away.
    fn auto_fists(&mut self, a: &mut Auto, me: Handle, dt: f32) -> bool {
        const WAYS: [&str; 7] = ["ohne Waffe", "ohne Waffe, Waffentasten gesperrt", "Mod steckt weg", "Mod steckt weg, Waffentasten gesperrt", "Taste steckt weg", "beste Waffe gesetzt", "ohne Zutun danach"];
        let Some(way) = WAYS.get(a.key) else { return true };
        let armed = self.game.armed(me);
        a.step += dt;
        // Six seconds to get the hands empty the way it says, nine to hit.
        if a.step < 6.0 {
            let draws = matches!(a.key, 2 | 3 | 4);
            let press = (0.5..0.65).contains(&a.step) || (2.0..2.15).contains(&a.step) && !armed && a.drawn == 0;
            if draws && press {
                self.game.press("INPUT_TOGGLE_HOLSTER");
            }
            a.drawn |= (draws && armed) as u32;
            if a.step > 3.5 && a.step - dt <= 3.5 {
                match a.key {
                    2 | 3 => self.game.bare_hands(me),
                    5 => {
                        let best = self.game.best_gun(me);
                        self.game.draw_gun(me, best);
                    }
                    _ => {}
                }
            }
            if a.key == 4 && (3.5..3.65).contains(&a.step) {
                self.game.press("INPUT_TOGGLE_HOLSTER");
            }
            return false;
        }
        // As it is at the cage, every frame.
        if matches!(a.key, 1 | 3) {
            self.game.no_weapon_buttons();
        }
        let blow = self.game.melee(me).0;
        // In the first, second and third part of the nine seconds.
        a.hits[(((a.step - 6.0) / 3.0) as usize).min(2)] += (blow && !a.walked) as u32;
        a.walked = blow;
        let beat = (a.step - 6.0) % 0.75;
        // With a gun in the hand the same button shoots.
        if beat < 0.15 && !armed {
            self.game.press(if (a.step - 6.0) % 1.5 < 0.75 { "INPUT_MELEE_ATTACK_LIGHT" } else { "INPUT_ATTACK" });
        }
        if a.step > 15.0 {
            let (sel, fists) = (self.game.selected(me), self.game.fists(me));
            self.test(format!("Faust {way}: {} Schläge auf 12 Tastendrücke, je 3 s {:?}, war bewaffnet {}, jetzt bewaffnet {armed}, gewählt {sel:08X}, leere Hand {fists:08X}", a.hits.iter().sum::<u32>(), a.hits, a.drawn == 1));
            (a.step, a.drawn, a.hits, a.walked) = (0.0, 0, [0; 3], false);
            a.key += 1;
            if a.key == WAYS.len() {
                self.test("FERTIG".into());
            }
        }
        false
    }

    /// The button is hammered all the time. One way after the other to keep the opponent from flinching, and what came of it.
    fn auto_flinch(&mut self, a: &mut Auto, me: Handle, foe: Handle, far: f32, dt: f32) {
        const WAYS: [&str; 8] = ["nichts", "Reaktionen sperren", "Schutz vor Nahkampf", "Merker 0 bis 7", "Merker 8 bis 15", "Merker 16 bis 23", "Merker 24 bis 31", "nichts, noch einmal"];
        let Some(name) = WAYS.get(a.key) else { return };
        // Nobody falls, and no cover of the mod comes in between.
        if let Some(b) = self.bout.as_mut() {
            b.c[0].hp = b.c[0].max;
            b.c[1].hp = b.c[1].max;
            b.never_covers();
        }
        if a.part == 0.0 {
            self.game.unmoved(foe, a.key, true);
        }
        a.part += dt;
        let (blow, react) = self.game.melee(foe);
        if far < 1.9 {
            a.near += dt;
            a.reacts += if react { dt } else { 0.0 };
            a.starts += (react && !a.turn) as u32;
        }
        a.turn = react;
        a.hits[1] += (blow && !a.walked) as u32;
        a.walked = blow;
        let mine = self.game.melee(me).0;
        a.hits[2] += (mine && !a.far) as u32;
        a.far = mine;
        if far > 1.5 {
            if a.step <= 0.0 && let Some(to) = self.game.position(foe) {
                a.step = 0.5;
                self.game.walk(me, to, 2.4, 900);
            }
        } else if a.punch <= 0.0 {
            a.punch = 0.6;
            a.hits[0] += 1;
        }
        if a.punch > 0.45 {
            self.game.press(if a.hits[0] % 2 == 0 { "INPUT_MELEE_ATTACK_LIGHT" } else { "INPUT_ATTACK" });
        }
        if a.part > 15.0 {
            self.game.unmoved(foe, a.key, false);
            let landed = self.bout.as_ref().map_or(0, |b| b.c[0].landed);
            self.test(format!("Zucken {name}: {} Zuckungen, {:.0} % der {:.0} s in Reichweite, {} Schlaege und {} Treffer der Figur bei {} Tasten, {} Schlaege des Gegners", a.starts, a.reacts / a.near.max(0.1) * 100.0, a.near, a.hits[2], landed - a.felt.min(landed), a.hits[0], a.hits[1]));
            (a.part, a.near, a.reacts, a.starts, a.hits, a.felt) = (0.0, 0.0, 0.0, 0, [0; 3], landed);
            a.key += 1;
            if a.key == WAYS.len() {
                self.test("FERTIG".into());
            }
        }
    }

    /// The player holds the block for half a minute, then hits for a while: which moves does the game use? After that the
    /// other one is told to do each of them, and a round of hammering at the end gives the numbers.
    fn auto_block(&mut self, a: &mut Auto, me: Handle, foe: Handle, far: f32, dt: f32) {
        const SEARCH: f32 = 50.0;
        const EACH: f32 = 3.0;
        if a.list.is_empty() {
            let path = option_env!("CAGE_LIST").unwrap_or("");
            a.list = std::fs::read(path).unwrap_or_default().chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
            if a.list.is_empty() {
                a.list = vec![1];
            }
            self.test(format!("Blocken: {} Bewegungen zur Auswahl", a.list.len()));
        }
        a.part += dt;
        let heal = |b: &mut crate::logic::bout::Bout| {
            b.c[0].hp = b.c[0].max;
            b.c[1].hp = b.c[1].max;
        };
        if a.part < SEARCH {
            self.bout.as_mut().map(heal);
            let blocks = a.part < SEARCH * 0.6;
            if blocks {
                self.game.press("INPUT_MELEE_BLOCK");
            } else if a.punch <= 0.0 {
                a.punch = 0.7;
            } else if a.punch > 0.5 {
                self.game.press("INPUT_MELEE_ATTACK_LIGHT");
            }
            if far > 1.6 && a.step <= 0.0 && !blocks && let Some(to) = self.game.position(foe) {
                a.step = 0.6;
                self.game.walk(me, to, 2.0, 900);
            }
            // So many a frame, for both of them.
            for _ in 0..160 {
                let move_ = a.list[a.look % a.list.len()];
                a.look += 1;
                for (who, h) in [("Figur", me), ("Gegner", foe)] {
                    if !a.seen.contains(&move_) && self.game.performs(h, move_) {
                        a.seen.push(move_);
                        let (blow, react) = self.game.melee(h);
                        self.test(format!("Bewegung {move_:08X}: {who} bei {:.1} s, Blocktaste {blocks}, Schlag {blow}, Abwehr {react}", a.part));
                    }
                }
            }
            return;
        }
        let n = a.seen.len().min(10);
        let k = ((a.part - SEARCH) / EACH) as usize;
        let t = (a.part - SEARCH) % EACH;
        if k < n {
            self.bout.as_mut().map(heal);
            self.stage.mute = true;
            let move_ = a.seen[k];
            let passed = |x: f32| t >= x && t - dt < x;
            if passed(0.1) {
                self.game.stop_tasks(foe);
                (a.near, a.reacts) = (0.0, 0.0);
            }
            if passed(0.2) {
                self.game.into_melee(foe, me, move_);
            }
            if passed(0.9) {
                self.game.nick(foe, me, 10);
            }
            if self.game.performs(foe, move_) {
                a.near += dt;
                a.reacts += if t > 0.95 { dt } else { 0.0 };
            }
            if t + dt >= EACH {
                self.test(format!("Gegner soll {move_:08X}: {:.2} s gesehen, davon {:.2} s nach einem Treffer, Abstand {far:.1}", a.near, a.reacts));
            }
            return;
        }
        // The round of hammering.
        self.stage.mute = false;
        let since = a.part - SEARCH - n as f32 * EACH;
        if since - dt <= 0.0 {
            self.test("Dauerschläge beginnen".into());
            a.hits = [0; 3];
        }
        let Some(b) = self.bout.as_ref() else { return };
        if since > 45.0 || b.over().is_some() {
            self.test(format!("Zahlen nach {since:.0} s: Figur {} Treffer, Gegner {} Schläge, {} Treffer, {} Befehle, {} überhört, Leben {:.0} / {:.0}", b.c[0].landed, b.c[1].thrown, b.c[1].landed, b.c[1].ordered, b.c[1].refused, b.c[0].hp, b.c[1].hp));
            self.test("FERTIG".into());
            a.part = f32::MIN;
            return;
        }
        if far > 1.6 {
            if a.step <= 0.0 && let Some(to) = self.game.position(foe) {
                a.step = 0.6;
                self.game.walk(me, to, 2.0, 900);
            }
        } else if a.punch <= 0.0 && !b.fists_rest() {
            a.punch = 0.65;
            self.game.press("INPUT_MELEE_ATTACK_LIGHT");
            self.game.nick(foe, me, 10);
        }
    }

    /// Three blows in a row, a moment to get out of the flinch, then one order to hit back. Which one is followed, and how soon?
    fn auto_answer(&mut self, a: &mut Auto, me: Handle, foe: Handle, far: f32, dt: f32) {
        const WAYS: [&str; 10] = [
            "nichts", "hinein, offen", "hinein, gesehener Schlag", "hinein, gelernter Schlag", "Schlag, gesehen", "Schlag, gelernt", "Aufgabe, offen", "Aufgabe, gesehen", "Aufgabe, gelernt", "abbrechen, dann hinein",
        ];
        const SEEN: u32 = 0x8969_9327;
        const LEARNED: [u32; 4] = [0xF8AD_0921, 0xE257_8F2B, 0x9FC9_3ED3, 0x8D1E_997E];
        const ROUNDS: usize = 4;
        let (turn, way) = (a.key / WAYS.len(), (a.key % WAYS.len() + a.key / WAYS.len() * 3) % WAYS.len());
        if turn >= ROUNDS {
            return;
        }
        self.stage.mute = true;
        if let Some(b) = self.bout.as_mut() {
            b.c[0].hp = b.c[0].max;
            b.c[1].hp = b.c[1].max;
            b.never_covers();
        }
        if a.part == 0.0 && far > 1.5 {
            if a.step <= 0.0 && let Some(to) = self.game.position(foe) {
                a.step = 0.6;
                self.game.walk(me, to, 2.4, 900);
            }
            return;
        }
        let was = a.part;
        a.part += dt;
        let passed = |t: f32| was <= t && a.part > t;
        if passed(0.0) || passed(0.7) || passed(1.4) {
            self.game.nick(foe, me, 10);
        }
        let (blow, react) = self.game.melee(foe);
        let learned = LEARNED[turn % 4];
        if passed(2.1) {
            // Still in the flinch now? Already on the way with one?
            (a.turn, a.far, a.near) = (react, blow, 0.0);
            match way {
                1 => self.game.into_melee(foe, me, 0),
                2 => self.game.into_melee(foe, me, SEEN),
                3 => self.game.into_melee(foe, me, learned),
                4 => a.walked = self.game.strike(foe, SEEN),
                5 => a.walked = self.game.strike(foe, learned),
                6 => self.game.melee_task(foe, me, 0),
                7 => self.game.melee_task(foe, me, SEEN),
                8 => self.game.melee_task(foe, me, learned),
                9 => self.game.stop_tasks(foe),
                _ => {}
            }
        }
        if way == 9 && passed(2.15) {
            self.game.into_melee(foe, me, SEEN);
        }
        if a.part > 2.13 && blow && a.near == 0.0 {
            a.near = a.part - 2.1;
        }
        if a.part > 4.0 {
            let (flinched, already, took, after) = (a.turn, a.far, a.walked, a.near);
            self.test(format!(
                "Antwort {}: {}, zuckte noch {flinched}, schlug schon {already}, angenommen {took}, Abstand {far:.1}, Runde {turn}",
                WAYS[way], if after > 0.0 { format!("schlaegt nach {after:.2} s") } else { "nichts".into() }
            ));
            (a.part, a.near, a.turn, a.far, a.walked) = (0.0, 0.0, false, false, false);
            a.key += 1;
            if a.key == WAYS.len() * ROUNDS {
                self.test("FERTIG".into());
            }
        }
    }

    /// In one and the same fight: thirty seconds without a gun, then one is drawn, the mod puts it away, and it is counted
    /// again, and so on. Only the time within reach counts.
    fn auto_compare(&mut self, a: &mut Auto, me: Handle, foe: Handle, far: f32, dt: f32) {
        let armed = self.game.armed(me);
        // The seconds of this part, how long within reach, how long with a gun.
        a.part += dt;
        let after = a.key % 2 == 1;
        if after && a.part < 5.0 {
            // The order to fight draws the best gun.
            if a.drawn == 0 && a.part - dt < 0.1 {
                self.game.combat(me, foe);
            }
            a.drawn |= armed as u32;
            if a.part > 3.0 && a.part - dt <= 3.0 {
                self.game.stop_tasks(me);
            }
            return;
        }
        let blow = self.game.melee(me).0;
        a.hits[0] += (blow && !a.walked) as u32;
        a.walked = blow;
        let landed = self.bout.as_ref().map_or(0, |b| b.c[0].landed);
        if a.hits[2] == 0 {
            (a.hits[1], a.hits[2]) = (landed, 1);
        }
        if far > 1.7 {
            if a.step <= 0.0 && let Some(to) = self.game.position(foe) {
                a.step = 0.6;
                a.far = true;
                self.game.walk(me, to, 2.0, 1500);
            }
        } else {
            a.near += dt;
            if std::mem::take(&mut a.far) {
                self.game.stop_tasks(me);
            }
            if a.punch <= 0.0 {
                a.punch = 0.75;
                a.turn = !a.turn;
            }
            if a.punch > 0.6 && !armed {
                self.game.press(if a.turn { "INPUT_MELEE_ATTACK_LIGHT" } else { "INPUT_ATTACK" });
            }
        }
        if a.part > if after { 35.0 } else { 30.0 } {
            let sel = self.game.selected(me);
            self.test(format!(
                "Vergleich {}: {} Schläge, {} Treffer in {:.0} s in Reichweite, war bewaffnet {}, jetzt bewaffnet {armed}, gewählt {sel:08X}",
                if after { "nach dem Wegstecken" } else if a.key == 0 { "ohne Waffe" } else { "danach ohne neue Waffe" }, a.hits[0], landed - a.hits[1].min(landed), a.near, a.drawn == 1
            ));
            (a.part, a.near, a.hits, a.drawn, a.walked) = (0.0, 0.0, [0; 3], 0, false);
            a.key += 1;
        }
    }

    /// The same cage in another light every time, from the inside and from the outside.
    fn bench_crowd(&mut self, a: &mut Auto) {
        // Height, range and strength at the lamps, range and strength over the middle; the old way has to come first.
        const PARTS: [(&str, Option<[f32; 5]>); 7] = [
            ("wie bisher", None), ("gleichmaessig", Some([4.5, 30.0, 200.0, 14.0, 60.0])), ("nur von den Lampen", Some([3.6, 22.0, 200.0, 0.0, 0.0])), ("nur von den Lampen, eng", Some([3.6, 13.0, 200.0, 0.0, 0.0])),
            ("Mitte stark", Some([3.6, 12.0, 30.0, 11.0, 300.0])), ("Mitte sehr stark", Some([3.6, 12.0, 60.0, 10.0, 1500.0])), ("tief von den Lampen", Some([2.4, 16.0, 400.0, 8.0, 60.0])),
        ];
        const LONG: f32 = if cfg!(test) { 0.05 } else { 9.0 };
        const FIRST: f32 = if cfg!(test) { 0.01 } else { 3.0 };
        let Some((name, light)) = PARTS.get(a.key / 2).copied() else { return };
        let out = a.key % 2 == 1;
        let ms = a.frame.replace(std::time::Instant::now()).map_or(0.0, |t| t.elapsed().as_secs_f32() * 1000.0);
        self.side_wait = 99.0;
        a.no_cage = false;
        self.stage.try_old = light.is_none();
        self.stage.try_light = light;
        if !a.running {
            a.t += ms / 1000.0;
            let ready = self.stage.settled();
            if ready && (cfg!(test) || a.key > 0 || a.t > 6.0) || a.t > 40.0 {
                if !ready {
                    self.test(format!("FEHLER Messung {name}: nicht bereit, {:?}", self.stage.count()));
                }
                if let Some(me) = self.game.player() {
                    self.game.place(me, if out { [-1068.6, 255.0, 3.1] } else { [-1067.7, 248.6, 3.1] }, std::f32::consts::PI);
                }
                (a.running, a.part, a.t) = (true, 0.0, 0.0);
                a.frames.clear();
            }
            return;
        }
        a.part += ms / 1000.0;
        if a.part > FIRST {
            a.frames.push(ms);
        }
        if a.part < LONG {
            return;
        }
        self.measured(a, &format!("{name}{}", if out { ", aussen" } else { "" }));
        (a.key, a.running) = (a.key + 1, false);
        if a.key == PARTS.len() * 2 {
            self.test("FERTIG".into());
        }
    }

    fn measured(&mut self, a: &mut Auto, name: &str) {
        let mut f = std::mem::take(&mut a.frames);
        f.sort_by(f32::total_cmp);
        let (n, sum) = (f.len().max(1) as f32, f.iter().sum::<f32>().max(0.001));
        let at = |share: f32| f.get(((n * share) as usize).min(f.len().saturating_sub(1))).copied().unwrap_or(0.0);
        let memory = std::fs::read_dir("/sys/class/drm").into_iter().flatten().flatten().filter_map(|d| std::fs::read_to_string(d.path().join("device/mem_info_vram_used")).ok()?.trim().parse::<u64>().ok()).max().unwrap_or(0);
        let clock = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        self.test(format!("Messung {name}: {:.1} Bilder/s, Mitte {:.1} ms, 99 % unter {:.1} ms, langsamstes {:.1} ms, {} Bilder, Grafikspeicher {:.1} GB, {:?}, Zeit {clock}", n * 1000.0 / sum, at(0.5), at(0.99), at(1.0), f.len(), memory as f64 / 1e9, self.stage.count()));
    }

    /// What costs the pictures: always from the same spot, one kind of things after the other is not drawn.
    fn bench(&mut self, a: &mut Auto) {
        const PARTS: [(&str, &str); 9] = [
            ("ohne Käfig", ""), ("alles an", ""), ("ohne Zuschauer", "crowd"), ("ohne Zaun", "fence"), ("ohne Lichter", "lights"), ("zehn filmen", ""),
            ("alles an, noch einmal", ""), ("von aussen, alles an", ""), ("von aussen, zwei boxen", ""),
        ];
        // Seconds of a part, and how many of them are thrown away.
        const LONG: f32 = if cfg!(test) { 0.1 } else { 20.0 };
        const FIRST: f32 = if cfg!(test) { 0.02 } else { 5.0 };
        let Some((name, out)) = PARTS.get(a.key).copied() else { return };
        let ms = a.frame.replace(std::time::Instant::now()).map_or(0.0, |t| t.elapsed().as_secs_f32() * 1000.0);
        a.no_cage = a.key == 0;
        // Two strangers only at the very end.
        if a.key < 8 {
            self.side_wait = 99.0;
        } else if self.side_wait > 2.0 {
            self.side_wait = 1.0;
        }
        if !a.running {
            let ready = match a.key {
                0 => self.in_view > 0.0,
                8 => self.mode == Mode::Fight,
                _ => self.stage.settled(),
            };
            a.t += ms / 1000.0;
            if ready && (a.key > 0 || cfg!(test) || a.t > 8.0) || a.t > 70.0 {
                if !ready {
                    self.test(format!("FEHLER Messung {name}: nicht bereit, {:?}, {:?}", self.mode, self.stage.count()));
                }
                if a.key > 0 {
                    self.stage.leave_out(&mut self.game, out);
                }
                if a.key == 5 {
                    self.stage.phones_up(&mut self.game, 10);
                }
                // In the middle of the cage, where the fight is, then from Crane's side.
                if let Some(me) = self.game.player().filter(|_| matches!(a.key, 0 | 7)) {
                    self.game.place(me, if a.key == 0 { [-1067.7, 248.6, 3.1] } else { [-1068.6, 255.0, 3.1] }, std::f32::consts::PI);
                }
                (a.running, a.part, a.t) = (true, 0.0, 0.0);
                a.frames.clear();
            }
            return;
        }
        a.part += ms / 1000.0;
        if a.part > FIRST {
            a.frames.push(ms);
        }
        if a.part < LONG {
            return;
        }
        let mut f = std::mem::take(&mut a.frames);
        f.sort_by(f32::total_cmp);
        let (n, sum) = (f.len().max(1) as f32, f.iter().sum::<f32>().max(0.001));
        let at = |share: f32| f.get(((n * share) as usize).min(f.len().saturating_sub(1))).copied().unwrap_or(0.0);
        let memory = std::fs::read_dir("/sys/class/drm").into_iter().flatten().flatten().filter_map(|d| std::fs::read_to_string(d.path().join("device/mem_info_vram_used")).ok()?.trim().parse::<u64>().ok()).max().unwrap_or(0);
        self.test(format!("Messung {name}: {:.1} Bilder/s, Mitte {:.1} ms, 99 % unter {:.1} ms, langsamstes {:.1} ms, {} Bilder, Grafikspeicher {:.1} GB, {:?}", n * 1000.0 / sum, at(0.5), at(0.99), at(1.0), f.len(), memory as f64 / 1e9, self.stage.count()));
        if a.key > 0 {
            self.stage.leave_out(&mut self.game, "");
        }
        (a.key, a.running) = (a.key + 1, false);
        if a.key == PARTS.len() {
            self.test("FERTIG".into());
        }
    }

    fn auto_button(&mut self, what: &str) -> Option<Press> {
        if let Mode::Menu(page) = self.mode.clone() {
            self.pick = match page {
                Page::Main => {
                    let row = match what {
                        "four" => Row::Four,
                        "card" => Row::Card,
                        "doctor" => Row::Doctor,
                        "survival" => Row::Survival(false),
                        _ => Row::Night,
                    };
                    self.rows().iter().position(|r| *r == row)?
                }
                Page::Late | Page::Next => 1,
                _ => 0,
            };
            return (self.menu_for > 0.6).then_some(Press::Use);
        }
        // The bets on two strangers opened instead: from there on to a fight of one's own.
        if self.ringside.is_some() {
            self.pick = 2;
            return (self.menu_for > 0.6).then_some(Press::Use);
        }
        match (self.mode == Mode::Open || self.side, self.hud.wants) {
            (true, Wants::Both) => Some(Press::Own),
            (true, Wants::Use) => Some(Press::Use),
            _ => None,
        }
    }

    fn auto_walk(&mut self, a: &mut Auto, me: Handle, dt: f32) {
        a.step -= dt;
        let (Some(r), Some(at), Some(way)) = (self.stage.ring, self.game.position(me), self.way()) else { return };
        if a.step > 0.0 {
            return;
        }
        a.step = 1.5;
        // The open door stands out on one side: always by the spot straight in front of it.
        let (front, inside) = (r.at(r.door, r.inner + 4.1), r.inside(at, 0.3));
        let here = crate::logic::ring::angle(at[1] - r.centre[1], at[0] - r.centre[0]);
        let off = (r.door - here + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        let to = match (way, inside) {
            (true, true) if flat(at, r.centre) < 1.6 => return,
            (true, true) => r.centre,
            (true, false) => if off.abs() < 0.22 { r.at(r.door, r.inner - 1.5) } else { front },
            (false, true) if flat(at, r.at(r.door, r.inner - 0.9)) < 0.9 || off.abs() < 0.3 && flat(at, r.centre) > 1.5 => front,
            (false, true) => r.at(r.door, r.inner - 0.9),
            (false, false) => return,
        };
        if !std::mem::replace(&mut a.walked, true) {
            self.test(format!("geht zur Tür, {:.1} m von der Mitte", flat(at, r.centre)));
        }
        self.game.walk(me, [to[0], to[1], to[2] + 1.0], 1.6, 3000);
    }

    fn auto_fight(&mut self, a: &mut Auto, me: Handle, what: &str, dt: f32, input: &mut Input) {
        if a.fights == 0.0 {
            a.punch = 1.0;
            (a.key, a.hits) = (0, [0; 3]);
            self.test(format!("Kampf läuft, {} Gegner im Käfig", (0..MEN).filter(|s| self.stage.body(*s).is_some()).count()));
        }
        a.fights += dt;
        if self.hud.count.as_ref().is_some_and(|c| c.2.is_some()) {
            // On the floor: hammers the button like anybody would.
            a.punch -= dt;
            if a.punch <= 0.0 {
                a.punch = 0.14;
                input.presses.push(Press::Use);
            }
            return;
        }
        if what == "lose" {
            return;
        }
        a.punch -= dt;
        a.step -= dt;
        let Some(at) = self.game.position(me) else { return };
        let out: Vec<bool> = self.fray.as_ref().map_or(vec![false; MEN], |f| f.m.iter().map(|m| m.out).collect());
        let mut near: Option<(f32, Handle)> = None;
        for slot in (0..MEN).filter(|s| !out[*s]) {
            let Some(h) = self.stage.body(slot).filter(|h| *h != me) else { continue };
            let Some(p) = self.game.position(h) else { continue };
            if near.is_none_or(|n| flat(p, at) < n.0) {
                near = Some((flat(p, at), h));
            }
        }
        let Some((far, foe)) = near else { return };
        let down = matches!(self.bout.as_ref().map(|b| b.phase), Some(Phase::Count { .. } | Phase::Break(_) | Phase::Reset(_)));
        if down {
            return;
        }
        if (a.fights / 5.0) as u32 != ((a.fights - dt) / 5.0) as u32 {
            let armed = self.game.armed(me);
            self.test(format!("Abstand {far:.1} m, bewaffnet {armed}, hingeschickt {}, Schläge je Taste {:?}", self.stage.went_in, a.hits));
        }
        if what == "flinch" {
            self.auto_flinch(a, me, foe, far, dt);
            return;
        }
        if what == "block" {
            self.auto_block(a, me, foe, far, dt);
            return;
        }
        if what == "answer" {
            self.auto_answer(a, me, foe, far, dt);
            return;
        }
        if what == "compare" {
            self.auto_compare(a, me, foe, far, dt);
            return;
        }
        // One round is enough: what the two of them did, and the run is over. Nobody swings at all: no use to go on.
        if what == "shirt" && a.cash.is_some() {
            let n = self.bout.as_ref().map(|b| (b.c[0].landed, b.c[1].thrown, b.c[1].landed, b.c[1].ordered, b.c[1].refused, b.c[0].hp / b.c[0].max, b.c[1].hp / b.c[1].max));
            let Some((landed, swings, hits, orders, refused, me_left, left)) = n else { return };
            if a.fights > 30.0 && swings == 0 {
                a.cash = None;
                self.test("ABBRUCH der Gegner schlägt nicht".into());
            } else if a.fights > 58.0 {
                a.cash = None;
                self.test(format!(
                    "Zahlen: {:.0} s, Figur {landed} Treffer, {} Deckungen, Gegner {swings} Schläge, {hits} Treffer, {orders} Befehle, {refused} überhört, Leben Figur {:.0} %, Gegner {:.0} %",
                    a.fights, self.covers, me_left * 100.0, left * 100.0
                ));
                self.test("FERTIG".into());
            }
        }
        // Every half minute the other one is put with the back to the fence and hit there: do they get away from it?
        if matches!(what, "main" | "shirt") && a.fights > 12.0 && let Some(ring) = self.ring() {
            let t = (a.fights - 12.0) % 30.0;
            let out = |p: V3| ring.inner - flat(p, ring.centre);
            if t < dt {
                let k = ((a.fights - 12.0) / 30.0) as u32 as f32 * 1.3;
                let (corner, front) = (ring.at(k, ring.inner - 0.45), ring.at(k, ring.inner - 1.45));
                let z = self.game.position(foe).map_or(ring.centre[2], |p| p[2]);
                self.game.place(foe, [corner[0], corner[1], z], crate::logic::ring::heading(corner, front));
                self.game.place(me, [front[0], front[1], z], crate::logic::ring::heading(front, corner));
                self.test(format!("Ecke: am Zaun, {:.1} m Platz dahinter", out(corner)));
            }
            for s in [2.0f32, 4.0, 6.0, 9.0] {
                if t >= s && t - dt < s && let Some(p) = self.game.position(foe) {
                    self.test(format!("Ecke nach {s:.0} s: {:.1} m vom Zaun, {far:.1} m vom Spieler", out(p)));
                }
            }
        }
        // Only stands there at first: the other one has to come.
        if what == "main" && a.fights < 20.0 {
            return;
        }
        // No order to fight: the game draws the best gun for that.
        if far > 1.7 {
            if (a.step <= 0.0 || a.step < -50.0) && let Some(to) = self.game.position(foe) {
                a.step = 0.6;
                self.game.walk(me, to, 2.0, 1500);
            }
            return;
        }
        // In reach: lets go of the walk, and hits with the button like anybody would.
        if a.step > -50.0 {
            a.step = -60.0;
            self.game.stop_tasks(me);
        }
        // The cover of the other one counts for the test, too.
        if self.bout.as_ref().is_some_and(|b| b.fists_rest()) {
            return;
        }
        if a.punch > 0.45 {
            self.game.press(["INPUT_MELEE_ATTACK", "INPUT_MELEE_ATTACK_LIGHT", "INPUT_ATTACK"][a.key]);
        }
        if a.punch > 0.0 {
            return;
        }
        a.punch = 0.6;
        a.hits[a.key] += self.game.melee(me).0 as u32;
        a.key = (a.key + 1) % 3;
        let before = self.bout.as_ref().map(|b| b.c[0].landed).or(self.fray.as_ref().map(|f| f.m[0].landed)).unwrap_or(0);
        a.dry = if before > a.felt { 0.0 } else { a.dry + 0.6 };
        a.felt = before;
        // The body of the player may not take orders. Then the blow is given to the other one, and it is said so.
        if a.dry > 4.0 || a.helped > 0 {
            a.helped += 1;
            if a.helped == 1 {
                self.test("eigene Treffer kommen nicht an: der Schaden wird direkt gegeben".into());
            }
            self.game.nick(foe, me, 10);
        }
    }
}
