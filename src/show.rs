//! The evening: where the cage is, the menu, who fights, the money. Every way out goes through `finish`.
use std::collections::VecDeque;
use crate::game::Game;
use crate::lang::{subtitle, t};
use crate::tr;
use crate::logic::bout::{Bout, End, Event, How, Look, PLAYER_HP, Phase, Plan, Rules, Side, Weight};
use crate::logic::career::{self, Career, Loaded, PER_ROUND, Progress, STAKES, SURVIVAL_ROUNDS, TIERS, fee, pot, survivor};
use crate::logic::fray::{Fray, MEN, News};
use crate::logic::invite::Why;
use crate::logic::mood::Mood;
use crate::logic::ring::{Ring, V3, candidates, flat, spread};
use crate::logic::rng::Rng;
use crate::logic::roster::{Fighter, fighters, in_form, trained};
use crate::logic::talk::{Cue, Say, Talk};
use crate::logic::seasons::{SEASON, slept};
use crate::places::{PLACES, Place};
use crate::sound::{Fx, Levels, Sound};
use crate::stage::{HIP_HOP, METAL, OPENING, Stage};
use std::path::PathBuf;
use std::sync::Arc;

/// The purse of the main event after two bouts before it, against the plain one.
const FULL_CARD: f32 = 1.5;
const BEFORE_YOU: u32 = 2;
/// Fights after a card that was won.
const AFTER_HOURS: u32 = 3;
/// What each of four puts in, by rung. The last one standing takes it all.
const EACH: [i64; 5] = [100, 250, 500, 1000, 2000];
/// Over within so many seconds: a fifth on top.
const QUICK: f32 = 30.0;
/// How often the police come to a bout of the player's, and after how many quiet ones at the earliest.
const RAID: f32 = 0.07;
const QUIET: u32 = 4;
/// A menu takes no choice in its first moments.
const MENU_REST: f32 = 0.45;
/// Time to bet on two strangers.
const BETTING: f32 = 15.0;
/// This close to Crane there is a word to be had.
const TALK_AT: f32 = 3.0;
/// From here on what happens in the cage is heard and shown.
const RINGSIDE: f32 = 22.0;
/// How long somebody has to be in the cage before the bout begins.
const STEPPED_IN: f32 = 1.2;
const SEEN_SWING: u32 = 0x8969_9327;
/// The cage of a place goes up when the player is this near, and down when they are this far.
const RAISE_AT: f32 = 130.0;
const GONE_AT: f32 = 200.0;
/// So long the world has to be in view without a break before anything is shown. The first pictures after a load
/// still lie under the loading screen.
pub const SETTLED: f32 = 3.0;
/// No weapons and no police up to here from the middle of the cage: ten metres around the fence.
const PEACE: f32 = 13.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Up,
    Down,
    Use,
    /// The second button at Crane: fight yourself.
    Own,
    Back,
}

#[derive(Clone, Debug, Default)]
pub struct Input {
    pub presses: Vec<Press>,
    pub bring: bool,
    pub stop: bool,
    /// The cage that was brought here stays on the map, or the nearest of those goes.
    pub keep: bool,
    pub forget: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub any_hour: bool,
    pub voices: bool,
    pub subtitles: bool,
    /// Crane writes when there is something to come for.
    pub texts: bool,
    /// The camera before the bell.
    pub camera: bool,
    /// Now and then the police come.
    pub raids: bool,
    /// Walks badly after a beating.
    pub limp: bool,
    /// Fights without a shirt.
    pub shirt_off: bool,
    /// Fewer people around the cage.
    pub small_crowd: bool,
    /// Two cars with their lights on it.
    pub cars: bool,
    /// Bouts of others before one's own on a full card.
    pub before: u32,
    /// How hard fighters hit, 1.0 is normal.
    pub hurt: f32,
    pub levels: Levels,
}

impl Default for Settings {
    fn default() -> Self {
        Self { any_hour: false, voices: true, subtitles: true, texts: true, camera: true, raids: true, limp: true, shirt_off: false, small_crowd: false, cars: false, before: BEFORE_YOU, hurt: 1.0, levels: Levels { crowd: 0.6, voice: 1.0, blows: 0.9 } }
    }
}

/// Which keys the mod wants for itself right now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Wants {
    #[default]
    Nothing,
    Use,
    Menu,
    /// `Use` and `Own`.
    Both,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MenuView {
    pub title: String,
    pub sub: String,
    pub items: Vec<(String, String)>,
    pub at: usize,
    /// What is in the wallet.
    pub cash: Option<i64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FightView {
    pub names: [String; 2],
    pub hp: [f32; 2],
    pub tank: [f32; 2],
    pub downs: [u32; 2],
    pub round: String,
    pub clock: f32,
    pub player: bool,
    /// What a fighter is up to, when it is worth a word.
    pub plan: [Option<&'static str>; 2],
}

/// One of four.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FourView {
    pub name: String,
    pub hp: f32,
    pub out: bool,
    /// Goes for the player right now.
    pub after_you: bool,
}

/// Everything the screen shows, handed over whole.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Buttons {
    #[default]
    Keys,
    Xbox,
    PlayStation,
}

/// So much off the bar within five seconds makes the crowd cheer.
const BEATING: f32 = 30.0;

/// Seconds that the end of a bet is to be seen.
const RESULT: f32 = 8.0;
/// The way from two strangers to a fight of your own.
pub const MORE: &str = "Fight yourself";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hud {
    pub wants: Wants,
    pub prompt: Option<(String, String)>,
    pub menu: Option<MenuView>,
    pub fight: Option<FightView>,
    /// The player first, then the three others.
    pub four: Vec<FourView>,
    /// Who lies there, the number, and the get-up bar of the player.
    pub count: Option<(String, u32, Option<f32>)>,
    pub banner: Option<(String, String)>,
    /// How a bet on two others ended: won, lost, or neither, and two lines about it.
    pub bet: Option<(Option<bool>, String, String)>,
    pub speech: Option<(String, String, bool)>,
    pub note: Option<String>,
    /// 1.0 right after the player was hit.
    pub red: f32,
    /// Where Crane's head is on the screen, and how far away he stands.
    pub crane: Option<([f32; 2], f32)>,
    /// The names over two others who box: where, how far away, and whether it is the second one.
    pub tags: Vec<(String, [f32; 2], f32, bool)>,
    /// The buttons to show: those of the thing that was touched last.
    pub pad: Buttons,
}

#[derive(Clone, Debug, PartialEq)]
enum Page {
    Main,
    Stake,
    Survival(bool),
    Four,
    Pick(usize, usize),
    OpenerStake(usize, usize, Side),
    Records,
    Cast,
    Ladder,
    Next,
    /// The card is won, and somebody else wants a go.
    Late,
    /// No question: whatever comes next on the full card.
    Card,
    /// Bets on the two in the cage, taken by Crane.
    Ringside,
    RingStake(Side),
    /// No question: the next opponent of the round comes in.
    Go,
}

/// The lines of Crane's menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Row {
    Night,
    Survival(bool),
    Bet,
    Card,
    Four,
    Records,
    Doctor,
    Leave,
}

#[derive(Clone, Debug, PartialEq)]
enum Card {
    Main { who: usize, stake: i64, odds: f32 },
    Opener { a: usize, b: usize, on: Side, stake: i64 },
    Gauntlet { who: usize, hard: bool },
    /// The player and three others, everyone against everyone.
    Four { who: [usize; 3], each: i64 },
}

impl Card {
    fn slots(&self) -> [Option<usize>; 2] {
        match self {
            Card::Main { who, .. } | Card::Gauntlet { who, .. } | Card::Four { who: [who, ..], .. } => [None, Some(*who)],
            Card::Opener { a, b, .. } => [Some(*a), Some(*b)],
        }
    }

    fn with_player(&self) -> bool {
        !matches!(self, Card::Opener { .. })
    }

    /// Everybody who has to come, and into which corner.
    fn bodies(&self) -> Vec<(usize, usize)> {
        match self {
            Card::Four { who, .. } => who.iter().enumerate().map(|(k, w)| (k + 1, *w)).collect(),
            _ => self.slots().into_iter().enumerate().filter_map(|(k, w)| w.map(|w| (k, w))).collect(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Mode {
    Idle,
    /// The cage stands, the player is free.
    Open,
    Menu(Page),
    CallIn { t: f32, swaps: u32 },
    /// The door is open until the player is where they belong.
    WalkIn { t: f32, there: f32 },
    Intro { t: f32, spoke: bool },
    /// Three, two, one.
    Ready { t: f32 },
    Fight,
    /// The same with four.
    Four,
    After { t: f32, next: Option<Page> },
    /// The police are here and everybody runs.
    Raid { t: f32 },
}

#[derive(Clone, Debug, Default)]
struct Run {
    beaten: u32,
    hp: f32,
    hard: bool,
    met: Vec<usize>,
}

impl Run {
    fn cleared(&self) -> u32 {
        self.beaten / PER_ROUND
    }

    /// Round from 1, place in it from 0.
    fn spot(&self) -> (u32, u32) {
        (self.cleared() + 1, self.beaten % PER_ROUND)
    }

    fn tier(&self) -> u32 {
        (self.cleared() * 2 / 3 + self.hard as u32).min(4)
    }

    fn name(&self) -> &'static str {
        if self.hard { t("Survival Hardcore") } else { t("Survival") }
    }
}

/// A full card: others box first, then the player.
#[derive(Clone, Debug, PartialEq)]
struct Night {
    foe: usize,
    left: u32,
    /// Bouts before the own one.
    all: u32,
}

struct Search {
    spots: Vec<V3>,
    at: usize,
}

pub struct Show {
    pub game: Game,
    pub career: Career,
    pub hud: Hud,
    pub log: Vec<String>,
    /// Ends without a result, for the tests.
    pub last_end: Option<End>,
    stage: Stage,
    sound: Arc<Sound>,
    dir: PathBuf,
    /// How often the opponent covered up in this bout.
    covers: u32,
    /// The game has said which language it is in.
    tongue: bool,
    talk: Talk,
    rng: Rng,
    mode: Mode,
    pick: usize,
    card: Option<Card>,
    run: Run,
    night: Option<Night>,
    mood: Mood,
    bout: Option<Bout>,
    look: Look,
    venue: Option<usize>,
    /// Called off by the player: stays down until they were away.
    shut: bool,
    closed: bool,
    greeted: bool,
    pin_wait: f32,
    ready: Option<V3>,
    search: Option<Search>,
    /// The measured places, and behind them the grounds of the player.
    places: Vec<&'static Place>,
    /// So many of them are not the player's grounds.
    fixed: usize,
    blips: Vec<Option<u32>>,
    pins_told: usize,
    slow: f32,
    pay_wait: f32,
    status: f32,
    trouble: f32,
    banner_for: f32,
    /// Stays through menus and whatever comes next, for as long as it says.
    result: Option<((Option<bool>, String, String), f32)>,
    note_for: f32,
    dirty: bool,
    set: Settings,
    pub last_foe: Option<usize>,
    time: f64,
    came_back_said: bool,
    caption: Option<u32>,
    /// Two strangers fight while nobody has asked for anything. The player is free all the time.
    side: bool,
    /// Until the next two walk out.
    side_wait: f32,
    /// The player is around the cage: no weapons, no police.
    caged: bool,
    /// What each of the two took in the last seconds, and when the crowd last cheered about that.
    beating: [VecDeque<(f64, f32)>; 2],
    cheered: f64,
    /// The two strangers, held up while the player only looks into Crane's book.
    parked: Option<(Mode, Option<Card>, Option<Bout>, f32)>,
    /// Watching a bout they asked for, and close enough to Crane.
    crane_near: bool,
    /// Distance of the player to the cage.
    away: f32,
    hinted: bool,
    /// Seconds the menu has been open: whoever hammers a key must not run through it unseen.
    menu_for: f32,
    /// Crane's menu while two strangers wait for the bell.
    ringside: Option<Page>,
    /// What the two in the cage look like.
    looks: [u64; MEN],
    fray: Option<Fray>,
    /// What was in the wallet when the menu opened.
    pub(crate) cash: Option<i64>,
    /// Seconds until the bets on two strangers close.
    bets: f32,
    /// The game is paused, and everything here with it.
    pub held: bool,
    /// Seconds the world has been in view since the last load.
    pub in_view: f32,
    /// Pressed in the settings, which can be open while the game is paused.
    asked: (bool, bool),
    /// The hour on the clock when it was last looked at, and seconds until the next look.
    clock: (Option<i32>, f32),
    /// Crane has something to write, in so many seconds.
    letter: Option<(Why, f32)>,
    /// Who he wrote about: they are there tonight.
    promised: Option<usize>,
    ground_asked: (bool, bool),
    /// Minutes until ten, while the player waits for it.
    waiting: Option<i32>,
    /// Who walks badly because of us, how much, and seconds until it is looked at again.
    limping: Option<(crate::game::Handle, f32)>,
    limp_check: f32,
    /// Which fight after a full card this is, from 1.
    extra: u32,
    /// Won since the cages opened: what the police would take.
    tonight: i64,
    /// Bouts of the player's own tonight, won and lost, not yet written about.
    bouts_tonight: [u32; 2],
    /// Seconds of the bout until the police come.
    raid: Option<f32>,
    /// On the run from them: what is at stake, how long already, and how long without a star.
    flight: Option<(i64, f32, f32)>,
    /// The police were here: nothing more tonight.
    stormed: bool,
    /// Seconds until the crowd shouts again.
    hoarse: f32,
    /// The model of the body that is played.
    hero: String,
    shirt: crate::shirt::Shirt,
    shirt_asked: bool,
    #[cfg(feature = "auto")]
    auto: auto::Auto,
}

/// A place without things of its own, in the shape of the others. There are at most a handful of them in a session.
fn plain(name: String, line: &'static str, at: V3, door: f32, crowd: usize) -> &'static Place {
    let a = door + 0.75;
    let host = [at[0] + 6.4 * a.cos(), at[1] + 6.4 * a.sin(), at[2]];
    let before = [at[0] + 9.0 * door.cos(), at[1] + 9.0 * door.sin(), at[2]];
    Box::leak(Box::new(Place { name: name.leak(), line, at, crowd, door, host: (host, crate::logic::ring::heading(host, before)), things: &[] }))
}

fn ground(i: usize, at: V3, door: f32) -> &'static Place {
    plain(if i == 0 { "Your Ground".into() } else { format!("Your Ground {}", i + 1) }, "Your ground. Our rules.", at, door, 20)
}

/// What the crowd shouts. Only to be read: there are no voices for it.
pub const DULL: [&str; 5] = ["We paid for this?", "One of you hit the other one!", "My grandmother moves more!", "Are you two dating?", "Wake me when it starts!"];
pub const WOW: [&str; 5] = ["Oh, that one landed!", "I heard that from here!", "More of that!", "Somebody find the tooth!", "That is going to swell!"];
pub const WORRIED: [&str; 4] = ["Get your arms up!", "Get off the fence!", "Breathe! Then hit back!", "Do not go down now!"];

impl Show {
    pub fn new(game: Game, sound: Arc<Sound>, dir: PathBuf, seed: u64) -> Self {
        let own = crate::files::read(&dir);
        crate::logic::roster::welcome(own.fighters, own.crowd);
        let (mut career, how) = career::load(&dir);
        let mut log = vec![format!(
            "save: {how:?}, {} wins, {} losses, rung {}, moves known {}/{}",
            career.wins, career.losses, career.tier, career.moves.len(), career.player_moves.len()
        )];
        let mut rng = Rng::new(seed);
        let mut dirty = career.people_the_ladder(&mut rng);
        log.push(format!("the ladder: {:?}, next {:?}", career.gates, career.gate()));
        log.extend(own.notes);
        let mut places: Vec<&'static Place> = PLACES.iter().collect();
        places.extend(own.places.into_iter().map(|p| plain(p.name, "Your ground. Our rules.", p.at, p.door, p.crowd)));
        let fixed = places.len();
        places.extend(career.grounds.iter().enumerate().map(|(i, g)| ground(i, g.at, g.door)));
        if career.open_bet > 0 {
            log.push(format!("the game was closed during a bout, {} go back", career.open_bet));
            career.owed = (career.owed + career.open_bet).min(career::MAX_PAYOUT);
            career.open_bet = 0;
            dirty = true;
        }
        if how == Loaded::Lost {
            log.push("the save was damaged and starts over; the old one is kept as career.broken".into());
        }
        Self {
            game, career, hud: Hud::default(), log, last_end: None, stage: Stage::new(seed ^ 0x51), sound, dir, talk: Talk::new(seed ^ 0x77),
            rng, mode: Mode::Idle, pick: 0, card: None, run: Run::default(), night: None, mood: Mood::default(), bout: None, look: Look::default(), venue: None,
            shut: false, closed: false, greeted: false, pin_wait: 0.0, ready: None, search: None, blips: Vec::new(), places, fixed, pins_told: 0, slow: 0.0, pay_wait: 3.0, status: 0.0, trouble: 0.0,
            banner_for: 0.0, result: None, note_for: 0.0, dirty, set: Settings::default(), last_foe: None, time: 0.0, came_back_said: false, caption: None, side: false, side_wait: 3.0, caged: false, beating: Default::default(), cheered: -99.0, crane_near: false, parked: None, away: 0.0, hinted: false, menu_for: 0.0, ringside: None, looks: [0; MEN], fray: None, cash: None, bets: 0.0, held: false, covers: 0, tongue: false, in_view: 0.0, asked: (false, false), clock: (None, 0.0), letter: None, promised: None, ground_asked: (false, false), waiting: None, limping: None, limp_check: 0.0, extra: 0, tonight: 0, bouts_tonight: [0; 2], raid: None, flight: None, stormed: false, hoarse: 0.0, hero: String::new(), shirt: Default::default(), shirt_asked: false,
            #[cfg(feature = "auto")]
            auto: Default::default(),
        }
    }

    /// The player is one of the two.
    pub fn with_player(&self) -> bool {
        self.card.as_ref().is_some_and(Card::with_player)
    }

    /// The player is in a bout of their own.
    pub fn boxing(&self) -> bool {
        self.stage.boxing()
    }

    pub fn time(&self) -> f64 {
        self.time
    }

    pub fn busy(&self) -> bool {
        self.stage.up()
    }

    /// For the phone: everything Crane wrote lately. Up to number `known` it is from before.
    pub fn letters(&self, known: u32) -> String {
        let items: Vec<_> = self.career.letters.iter().map(|(n, text)| serde_json::json!({ "n": n, "text": text, "old": *n <= known })).collect();
        serde_json::json!({
            "name": "cage_nights:letters",
            "payload": {
                "subtitle": t("Cage fights, 22:00 to 6:00"),
                "no_calls": t("I do not take calls. Every night from 22:00 to 6:00, look for the fists on your map."),
                "items": items,
            },
        })
        .to_string()
    }

    pub fn last_letter(&self) -> u32 {
        self.career.letters.last().map_or(0, |l| l.0)
    }

    /// The player, not two others they only watch.
    pub fn in_a_fight(&self) -> bool {
        self.fighting() && !self.side
    }

    pub fn fighting(&self) -> bool {
        matches!(self.mode, Mode::Fight | Mode::Four)
    }

    fn quiet(&mut self) {
        self.sound.mix(|m| m.hush());
        self.hud.speech = None;
        if let Some(id) = self.caption.take() {
            self.game.end_subtitle(id);
        }
    }

    fn say(&mut self, line: Option<Say>) {
        match line {
            None => {}
            Some(Say::Stop) => self.quiet(),
            Some(Say::Start(line)) => {
                self.quiet();
                if line.spoken()
                    && let Some(seconds) = self.sound.say(&line.id)
                {
                    self.talk.lasts(seconds);
                }
                if self.set.subtitles && line.spoken() {
                    self.caption = self.game.subtitle(&format!("{}: {}", line.who, subtitle(&line)), 6.0);
                    // The game would not show it: the mod's own line does.
                    if self.caption.is_none() {
                        self.hud.speech = Some((line.who.clone(), subtitle(&line).to_owned(), line.fighter.is_some()));
                    }
                }
            }
        }
    }

    /// Whether the player is part of it: everything between strangers is only heard close by.
    fn heard(&self) -> bool {
        !self.side || self.away < RINGSIDE
    }

    fn announce(&mut self, cue: &str) {
        if !self.heard() {
            return;
        }
        let s = self.talk.announce(cue);
        self.say(s);
    }

    fn speaks(&mut self, who: usize, cue: Cue) {
        if !self.heard() {
            return;
        }
        let s = self.talk.fighter(who, cue);
        self.say(s);
    }

    fn fx(&self, fx: Fx, gain: f32) {
        if !self.heard() {
            return;
        }
        let gain = if self.side { gain * (1.2 - self.away / RINGSIDE).clamp(0.1, 1.0) } else { gain };
        self.sound.mix(|m| m.play(fx, gain));
    }

    fn banner(&mut self, big: impl Into<String>, small: impl Into<String>, seconds: f32) {
        // Strangers get no headline across the screen.
        if self.side {
            return;
        }
        self.hud.banner = Some((big.into(), small.into()));
        self.banner_for = seconds;
    }

    fn note(&mut self, text: impl Into<String>, seconds: f32) {
        self.hud.note = Some(text.into());
        self.note_for = seconds;
    }

    fn save(&mut self) {
        self.dirty = false;
        if let Err(e) = career::save(&self.dir, &self.career) {
            self.log.push(format!("saving failed: {e}"));
        }
    }

    /// One frame inside the game's script time.
    pub fn tick(&mut self, dt: f32, input: &Input, set: &Settings) {
        let dt = if dt.is_finite() { dt.clamp(0.0, 0.25) } else { 0.0 };
        self.asked = (self.asked.0 | input.bring, self.asked.1 | input.stop);
        self.ground_asked = (self.ground_asked.0 | input.keep, self.ground_asked.1 | input.forget);
        let held = !self.closed && self.game.paused();
        if held != self.held {
            self.held = held;
            self.sound.mix(|m| m.held = held);
            if self.stage.up() {
                self.log.push(if held { "paused" } else { "goes on" }.into());
            }
        }
        if !self.closed && self.stage.up() && (self.game.loading() || !held && self.stage.swept_away(&mut self.game, dt)) {
            self.finish("another save is being loaded");
        }
        // Another save can be loaded with the pause flags up all the way.
        if !self.stage.up() && self.game.loading() {
            self.in_view = 0.0;
            self.asked = (false, false);
            // Another save, another evening.
            (self.clock, self.letter, self.promised) = ((None, 0.0), None, None);
            (self.waiting, self.flight, self.tonight, self.limping, self.limp_check, self.stormed) = (None, None, 0, None, 0.0, false);
            self.bouts_tonight = [0; 2];
        }
        // No clock, no word, no order while the game stands still.
        if held {
            return;
        }
        self.runs(dt);
        if !self.tongue && self.in_view > 0.0 && let Some(id) = self.game.language().filter(|id| *id != 0) {
            self.tongue = true;
            let l = crate::lang::from_game(id);
            crate::lang::set_game(l);
            let _ = std::fs::write(self.dir.join("language.txt"), l.to_string());
            self.log.push(format!("the game's language: {id:08X}, {}", crate::lang::NAMES[l]));
        }
        if !self.closed && !self.stage.up() && !self.seen(dt) {
            // What still has to go goes, everything else waits. A wallet filled now could belong to the save that leaves.
            self.stage.sweep(&mut self.game, dt);
            self.sound.mix(|m| m.on = false);
            self.quiet();
            // A place that was looked for belongs to where the player was.
            if self.search.take().is_some() | self.ready.take().is_some() {
                self.log.push("the search for a place ends: the world was out of sight".into());
            }
            self.hud = Hud::default();
            self.slow = 0.0;
            return;
        }
        let input = &Input { presses: input.presses.clone(), bring: self.asked.0, stop: self.asked.1, keep: self.ground_asked.0, forget: self.ground_asked.1 };
        self.asked = (false, false);
        self.ground_asked = (false, false);
        self.time += dt as f64;
        self.set = *set;
        self.stage.small = set.small_crowd;
        self.stage.parking = set.cars;
        self.talk.fighters_on = set.voices;
        self.sound.alive();
        self.sound.mix(|m| m.levels = set.levels);
        for n in self.sound.notes() {
            self.log.push(n);
        }
        self.hud.red = (self.hud.red - dt * 2.5).max(0.0);
        self.banner_for -= dt;
        if self.banner_for <= 0.0 {
            self.hud.banner = None;
        }
        self.note_for -= dt;
        if self.note_for <= 0.0 {
            self.hud.note = None;
        }
        self.pay(dt);
        self.career.rest(dt);
        if input.stop && (self.stage.up() || self.search.is_some()) {
            self.finish("stopped in the settings");
            self.shut = true;
        }
        self.stage.sweep(&mut self.game, dt);
        if self.closed {
            return;
        }
        self.grounds(input);
        self.pins(dt);
        self.post(dt);
        self.body(dt);
        if self.stage.up() {
            self.evening(dt, input);
        } else {
            self.around(dt, input);
        }
        self.talk.unhurried = !self.fighting();
        let s = self.talk.tick(dt);
        self.say(s);
        for n in self.stage.notes.drain(..) {
            self.log.push(n);
        }
        if self.dirty {
            self.save();
        }
        self.draw();
        self.sign();
        if let Some((_, left)) = &mut self.result {
            *left -= dt;
            if *left <= 0.0 {
                self.result = None;
            }
        }
        self.hud.bet = self.result.as_ref().map(|r| r.0.clone());
        if let Some(m) = self.hud.menu.as_mut() {
            m.cash = self.cash;
        }
    }

    // --- money ---

    fn owe(&mut self, amount: i64) {
        self.career.owed = (self.career.owed + amount.max(0)).min(career::MAX_PAYOUT);
        self.dirty = true;
        self.pay_wait = 0.0;
    }

    /// Hands over what is owed in parts, until the wallet has it.
    fn pay(&mut self, dt: f32) {
        self.pay_wait -= dt;
        if self.career.owed <= 0 || self.pay_wait > 0.0 {
            return;
        }
        self.pay_wait = 2.0;
        if self.game.player().is_none() {
            return;
        }
        let part = self.career.owed.min(10_000);
        let Some(before) = self.game.cash() else { return };
        let after = self.game.move_cash(part);
        // Another look, because an answer can be lost although the money arrived.
        let now = after.or_else(|| self.game.cash());
        if now.is_some_and(|n| n >= before + part) {
            self.career.owed -= part;
            self.dirty = true;
            self.log.push(format!("paid {part}, wallet {before} -> {now:?}, still owed {}", self.career.owed));
        } else {
            self.log.push(format!("the wallet did not take {part} ({before} -> {now:?}), later again"));
        }
    }

    /// Takes the stake. False: nothing was taken.
    fn take(&mut self, stake: i64) -> bool {
        if stake == 0 {
            return true;
        }
        let Some(before) = self.game.cash() else {
            self.log.push(format!("stake {stake}: the wallet cannot be read"));
            self.note(t("Your wallet is out of reach right now."), 4.0);
            return false;
        };
        if before < stake {
            self.log.push(format!("stake {stake}: only {before} in the wallet"));
            self.note(tr!("Not enough cash. You carry ${1}.", before), 4.0);
            return false;
        }
        let after = self.game.move_cash(-stake).or_else(|| self.game.cash());
        if after.is_none_or(|a| a > before - stake) {
            self.log.push(format!("stake {stake} was not taken ({before} -> {after:?})"));
            self.note(t("The bookie would not take your bet."), 4.0);
            return false;
        }
        self.career.open_bet = stake;
        self.save();
        self.log.push(format!("stake {stake} taken, wallet {before} -> {after:?}"));
        true
    }

    fn refund(&mut self) {
        let stake = std::mem::take(&mut self.career.open_bet);
        if stake > 0 {
            self.log.push(format!("stake {stake} goes back"));
            self.owe(stake);
        }
    }

    // --- Crane writes ---

    /// Looks at the clock once a second. A message comes when the cages open while the player is about, never because a
    /// save from the middle of the night was loaded.
    fn post(&mut self, dt: f32) {
        self.clock.1 -= dt;
        if self.clock.1 <= 0.0 {
            self.clock.1 = 1.0;
            if let Some(now) = self.game.hour() {
                let open = |h: i32| !(6..22).contains(&h);
                let before = self.clock.0.replace(now);
                if self.waiting.is_none() && before.is_some_and(|b| slept(b, now)) && self.career.sleep() {
                    self.log.push("slept: nothing hurts any more".into());
                    self.note(t("You slept it off."), 4.0);
                    self.dirty = true;
                }
                if before.is_some_and(|b| !open(b)) && open(now) {
                    self.promised = None;
                    (self.tonight, self.bouts_tonight) = (0, [0; 2]);
                    self.letter = self.career.opening().map(|why| (why, 4.0 + 12.0 * self.rng.unit()));
                    self.dirty = true;
                } else if !open(now) {
                    (self.promised, self.letter, self.stormed) = (None, None, false);
                    if let Some(s) = self.career.night_over() {
                        self.career.season_news = true;
                        self.log.push(format!("season {} is over: {}-{}, {} earned", s.number, s.wins, s.losses, s.earned));
                    }
                    self.dirty |= before.is_some_and(open);
                } else if (2..6).contains(&now) && self.letter.take().is_some() {
                    self.log.push("Crane does not write any more tonight".into());
                }
            }
        }
        let Some((why, wait)) = self.letter.as_mut().map(|(w, t)| { *t -= dt; (w.clone(), *t) }) else { return };
        if wait > 0.0 {
            return;
        }
        if !self.set.texts || self.stage.up() {
            // Not wanted, or the player is at the cage already.
            self.letter = None;
            return;
        }
        let Some((h, at)) = self.game.player().and_then(|h| self.game.position(h).map(|p| (h, p))) else { return };
        if self.game.on_mission() || self.game.dead(h) || self.game.faded() || self.game.wanted(h) > 0 {
            self.letter = Some((why, 5.0));
            return;
        }
        self.letter = None;
        let text = self.words(&why, at);
        let sent = self.game.text_message("Crane", &text, 10.0);
        self.career.letter(&text);
        if !sent {
            self.note(format!("Crane: {text}"), 10.0);
        }
        self.career.texted();
        self.dirty = true;
        self.log.push(format!("Crane writes ({why:?}), on the phone: {sent}: {text}"));
    }

    /// Whoever is named in it is kept for the player until the morning.
    fn words(&mut self, why: &Why, at: V3) -> String {
        let near = self.places.iter().min_by(|a, b| flat(a.at, at).total_cmp(&flat(b.at, at))).map_or("", |p| p.name);
        if *why == Why::First {
            return tr!("Crane here. I put on cage fights, every night from 22:00 to 6:00. The fists on your map are mine. {1} is closest.", near);
        }
        if *why == Why::Season && let Some(s) = self.career.last_season.clone() {
            self.career.season_news = false;
            return tr!("Season {1} is done: {2} won, {3} lost, ${4} made. A new one starts tonight. {5} is closest.", s.number, s.wins, s.losses, s.earned.max(0), near);
        }
        let who = match why {
            Why::Grudge(id) => fighters().iter().position(|f| f.id == *id),
            _ => None,
        };
        let who = who.unwrap_or_else(|| self.challenger());
        self.promised = Some(who);
        let (name, purse) = (fighters()[who].name.as_str(), self.career.purse());
        match why {
            Why::Gate => tr!("{1} says nobody gets past. Win, and they will call you {2}. ${3} on top. {4} is closest.", name, t(TIERS[(self.career.tier + 1).min(4) as usize]), purse, near),
            Why::Belt => tr!("The belt is on the line tonight. You against {1}, ${2} for the winner. {3} is closest.", name, purse, near),
            Why::Defend => tr!("{1} wants your belt. ${2} if you keep it. {3} is closest.", name, purse, near),
            Why::Grudge(_) => tr!("{1} tells everybody how you went down. Come and shut that mouth. {2} is closest.", name, near),
            Why::Rung => tr!("They call you {1} now. {2} does not buy it. ${3} says you can prove it. {4} is closest.", t(TIERS[self.career.tier as usize]), name, purse, near),
            _ => tr!("Good card tonight, and {1} needs somebody to hit. ${2} if you win. {3} is closest.", name, purse, near),
        }
    }

    /// The next one for the player: whoever Crane wrote about, or somebody from the pack.
    fn challenger(&mut self) -> usize {
        let of = |id: &str| fighters().iter().position(|f| f.id == id);
        if let Some(who) = self.promised.or_else(|| self.career.gate().and_then(of)) {
            return who;
        }
        let later: Vec<usize> = self.career.still_above().iter().filter_map(|id| of(id)).collect();
        self.opponent(&later)
    }

    // --- the player's body ---

    /// Which of the two heroes this is: each has injuries of their own.
    fn me(&self) -> String {
        self.hero.clone()
    }

    /// Limps when hurt, and walks as usual in a bout, in a car, and as soon as it is over.
    fn body(&mut self, dt: f32) {
        self.shirt.tick(&mut self.game, dt);
        // Off on the way in, on again as soon as it is over. A cage full of trouble counts as over.
        let inside = self.set.shirt_off && self.with_player() && matches!(self.mode, Mode::WalkIn { .. } | Mode::Intro { .. } | Mode::Ready { .. } | Mode::Fight | Mode::Four);
        if inside && !self.shirt.is_off() && !self.shirt_asked {
            self.shirt_asked = true;
            if let Some(h) = self.game.player() {
                let told = self.shirt.take_off(&mut self.game, h);
                self.log.push(told);
            }
        } else if !inside {
            self.shirt_asked = false;
            self.log.extend(self.shirt.put_on(&mut self.game));
        }
        self.limp_check -= dt;
        if self.limp_check > 0.0 {
            return;
        }
        self.limp_check = 2.0;
        let Some(h) = self.game.player() else { return };
        self.hero = format!("{:016X}", self.game.model(h));
        let busy = self.stage.boxing() || matches!(self.mode, Mode::WalkIn { .. } | Mode::Intro { .. } | Mode::Ready { .. } | Mode::Fight | Mode::Four) && self.with_player();
        let how = [0.0, 0.5, 1.0][self.career.injury(&self.me()) as usize];
        let how = if !self.set.limp || busy || self.game.in_vehicle(h) || self.game.on_mission() { 0.0 } else { how };
        match self.limping {
            // Somebody else is played now: the other one walks as usual again.
            Some((old, _)) if old != h => {
                if self.game.exists(old) {
                    self.game.limp(old, 0.0);
                }
                self.limping = None;
                self.limp_check = 0.0;
            }
            Some((_, was)) if how == 0.0 || was != how => {
                self.game.limp(h, how);
                self.limping = (how > 0.0).then_some((h, how));
            }
            None if how > 0.0 => {
                self.game.limp(h, how);
                self.limping = Some((h, how));
                self.log.push(format!("walks badly, {how}"));
            }
            _ => {}
        }
    }

    fn at_doctor(&mut self, h: crate::game::Handle, at: V3) -> bool {
        if self.career.injury(&self.me()) == 0 || self.running() || self.game.in_vehicle(h) {
            return false;
        }
        let Some(doc) = self.stage.doctor(&mut self.game) else { return false };
        let crane = self.stage.crane(&mut self.game).map_or(f32::MAX, |c| flat(c, at));
        flat(doc, at) < 2.2 && flat(doc, at) < crane
    }

    fn treat(&mut self) {
        let fee = self.career.doctor_fee(&self.me());
        let Some(before) = self.game.cash() else {
            self.note(t("Your wallet is out of reach right now."), 4.0);
            return;
        };
        if before < fee {
            self.note(tr!("Not enough cash. You carry ${1}.", before), 4.0);
            return;
        }
        let after = self.game.move_cash(-fee).or_else(|| self.game.cash());
        if after.is_none_or(|a| a > before - fee) {
            self.log.push(format!("the doctor's {fee} were not taken ({before} -> {after:?})"));
            return;
        }
        let me = self.me();
        self.career.patch_up(&me);
        self.career.sore = 0.0;
        self.career.earned -= fee;
        self.limp_check = 0.0;
        self.log.push(format!("patched up for {fee}"));
        self.note(t("Good as new. Try to duck next time."), 4.0);
        self.save();
    }

    // --- waiting for the night ---

    /// The clock runs until ten, in a few seconds. Any trouble stops it where it is.
    fn wait(&mut self, dt: f32) -> bool {
        let Some(left) = self.waiting else { return false };
        let stop = match self.game.player() {
            Some(h) => self.game.dead(h) || self.game.wanted(h) > 0 || self.game.on_mission() || self.game.in_vehicle(h),
            None => true,
        };
        if stop || left <= 0 || self.game.hour().is_none_or(|h| !(6..22).contains(&h)) {
            self.waiting = None;
            self.slow = 0.0;
            return false;
        }
        // A whole day in six seconds.
        let step = ((240.0 * dt) as i32).clamp(1, 20).min(left.max(1));
        self.game.later(step);
        self.waiting = Some(left - step);
        self.hud.prompt = None;
        self.hud.wants = Wants::Nothing;
        true
    }

    // --- grounds of the player's own ---

    fn grounds(&mut self, input: &Input) {
        if input.keep {
            let ring = self.stage.ring.filter(|_| self.stage.up() && self.venue.is_none());
            let text = match ring {
                None => t("Bring the cage somewhere first, then keep it there."),
                Some(r) if self.places.iter().any(|p| flat(p.at, r.centre) < 60.0) => t("There is a cage here already."),
                Some(r) => {
                    if self.career.add_ground(r.centre, r.door) {
                        let place = ground(self.career.grounds.len() - 1, r.centre, r.door);
                        self.places.push(place);
                        self.pin_wait = 0.0;
                        self.log.push(format!("kept as {}: {:?}", place.name, r.centre));
                        self.save();
                        t("This one stays on your map.")
                    } else {
                        t("You have enough cages. Give one up first.")
                    }
                }
            };
            self.note(text, 5.0);
        }
        if input.forget {
            let at = self.game.player().and_then(|h| self.game.position(h));
            let near = at.and_then(|at| (self.fixed..self.places.len()).min_by(|a, b| flat(self.places[*a].at, at).total_cmp(&flat(self.places[*b].at, at))));
            let Some(i) = near else {
                self.note(t("You have no cage of your own."), 4.0);
                return;
            };
            if self.stage.up() {
                self.finish("a ground is given up");
            }
            self.log.push(format!("given up: {}", self.places[i].name));
            self.career.grounds.remove(i - self.fixed);
            self.places.truncate(self.fixed);
            self.places.extend(self.career.grounds.iter().enumerate().map(|(i, g)| ground(i, g.at, g.door)));
            // The names move up: all of their pins are made anew.
            for id in self.blips.drain(self.fixed.min(self.blips.len())..).flatten() {
                self.game.remove_blip(id);
            }
            self.pin_wait = 0.0;
            self.note(t("Gone from your map."), 4.0);
            self.save();
        }
    }

    // --- the crowd shouts ---

    fn shout(&mut self, mood: &str) {
        if self.hoarse > 0.0 || !self.heard() {
            return;
        }
        let what: &[&str] = match mood {
            "dull" => &DULL,
            "wow" => &WOW,
            _ => &WORRIED,
        };
        let all: Vec<String> = what.iter().map(|w| t(w).to_owned()).collect();
        let say = self.talk.crowd(mood, &all, t("Crowd"));
        if let Some(Say::Start(line)) = &say {
            self.hoarse = 9.0;
            self.log.push(format!("somebody shouts: {}, {}", line.id, line.text));
            self.say(say);
        }
    }

    // --- the police ---

    #[cfg(test)]
    pub fn raid_in(&mut self, seconds: f32, won: i64) {
        (self.raid, self.tonight) = (Some(seconds), won);
    }

    fn police(&mut self) {
        self.raid = None;
        self.career.calm_nights = 0;
        self.log.push(format!("the police come, {} won tonight", self.tonight));
        if let Some(b) = self.bout.as_mut() {
            b.stop("the police");
            self.last_end = b.over();
        }
        self.sum_up();
        self.refund();
        let hush = self.talk.clear();
        self.say(Some(hush));
        self.stage.scatter(&mut self.game);
        self.bout = None;
        self.card = None;
        self.night = None;
        self.extra = 0;
        self.hud = Hud::default();
        self.banner(t("Police!"), t("Everybody out. Do not get caught."), 5.0);
        if let Some(h) = self.game.player() {
            self.game.set_wanted(h, 2);
            let stars = self.game.wanted(h);
            self.log.push(format!("raid stars: asked for 2, now {stars}"));
        }
        self.flight = Some((self.tonight, 0.0, 0.0));
        self.mode = Mode::Raid { t: 0.0 };
        self.save();
    }

    /// The cage stands while everybody runs, then it is taken down. Nothing more here tonight.
    fn raided(&mut self, t: f32, dt: f32) {
        self.mode = Mode::Raid { t };
        self.stage.hold(&mut self.game, dt);
        let at = self.game.player().and_then(|h| self.game.position(h));
        let far = at.zip(self.stage.ring).is_none_or(|(p, r)| flat(p, r.centre) > 60.0);
        if t > 40.0 || far && t > 6.0 {
            self.finish("the police were here");
            self.stormed = true;
        }
    }

    /// Runs on after the cage is gone, until the player is rid of them or caught. Looked at even when the screen is dark.
    fn runs(&mut self, dt: f32) {
        let Some((sum, age, clear)) = self.flight else { return };
        let Some(h) = self.game.player() else { return };
        let stars = self.game.wanted(h);
        let caught = self.game.dead(h) || self.game.faded() && stars > 0;
        let clear = if stars == 0 { clear + dt } else { 0.0 };
        self.flight = Some((sum, age + dt, clear));
        if caught {
            self.flight = None;
            let take = sum.min(self.game.cash().unwrap_or(0)).clamp(0, 100_000);
            if take > 0 {
                self.game.move_cash(-take);
                self.career.earned -= take;
            }
            self.tonight = 0;
            self.dirty = true;
            self.log.push(format!("caught: {take} of {sum} are gone"));
            if take > 0 {
                self.letter_now(tr!("They got you. ${1} from tonight, gone. Keep your head down for a while.", take));
            }
        } else if clear > 3.0 && age > 8.0 || age > 900.0 {
            self.flight = None;
            self.log.push(format!("got away with {sum}"));
            self.letter_now(t("You got out. Good. They will lose interest, they always do. See you tomorrow night.").to_owned());
        }
    }

    fn count_tonight(&mut self, won: Option<bool>) {
        match won {
            Some(true) => self.bouts_tonight[0] += 1,
            Some(false) => self.bouts_tonight[1] += 1,
            None => {}
        }
    }

    /// The player went home: how it was, and who comes next.
    fn goodbye(&mut self) {
        let [won, lost] = std::mem::take(&mut self.bouts_tonight);
        if won + lost == 0 || !self.set.texts || self.flight.is_some() {
            return;
        }
        let next = self.career.gate().and_then(|id| fighters().iter().find(|f| f.id == *id)).map(|f| f.name.clone());
        let text = match next {
            Some(name) => tr!("That was {1} won and {2} lost, ${3} for you. Next is {4}. Rest up.", won, lost, self.tonight.max(0), name),
            None => tr!("That was {1} won and {2} lost, ${3} for you. Come back soon.", won, lost, self.tonight.max(0)),
        };
        self.log.push(format!("goodbye: {text}"));
        self.letter_now(text);
    }

    fn letter_now(&mut self, text: String) {
        self.career.letter(&text);
        self.dirty = true;
        if !self.game.text_message("Crane", &text, 8.0) {
            self.note(format!("Crane: {text}"), 8.0);
        }
    }

    // --- nobody fights yet ---

    /// The pins are always on the map, whatever the hour: a place nobody can see looks broken. They belong to the script
    /// of the game they were made under and go away with it, so they are looked after.
    fn pins(&mut self, dt: f32) {
        self.pin_wait -= dt;
        if self.pin_wait > 0.0 || self.game.player().is_none() {
            return;
        }
        self.pin_wait = 1.0;
        self.blips.resize(self.places.len(), None);
        for (place, pin) in self.places.iter().zip(&mut self.blips) {
            if pin.is_some_and(|id| !self.game.blip_there(id)) {
                *pin = None;
            }
            if pin.is_none() {
                *pin = self.game.add_blip(place.at, &format!("Cage Nights: {} (22:00-06:00)", place.name));
            }
        }
        // Told once per change, so a missing pin can be traced.
        let pins = self.blips.iter().flatten().count();
        if pins != self.pins_told {
            self.pins_told = pins;
            self.log.push(format!("{pins} of {} cages are on the map. {}", self.places.len(), self.commands()));
        }
    }

    fn around(&mut self, dt: f32, input: &Input) {
        self.sound.mix(|m| m.on = false);
        if let Some(centre) = self.ready {
            if self.stage.warm(&mut self.game, dt) {
                self.ready = None;
                self.open(centre);
            }
            return;
        }
        if self.search.is_some() {
            self.searching();
            return;
        }
        if input.bring {
            self.bring();
            return;
        }
        if self.wait(dt) {
            return;
        }
        let asks = self.hud.wants == Wants::Use && input.presses.contains(&Press::Use);
        self.slow -= dt;
        if self.slow > 0.0 && !asks {
            return;
        }
        self.slow = 0.25;
        self.hud.prompt = None;
        self.hud.wants = Wants::Nothing;
        let Some(h) = self.game.player() else { return };
        let Some(at) = self.game.position(h) else { return };
        let near = self.places.iter().position(|p| flat(p.at, at) < RAISE_AT && (p.at[2] - at[2]).abs() < 60.0);
        let Some(i) = near else {
            self.shut = false;
            // Parts asked for on the way to a place that was not reached.
            self.stage.strike_down(&mut self.game);
            return;
        };
        let place = self.places[i];
        let trouble = self.game.dead(h) || self.game.faded() || self.game.on_mission();
        if self.shut || trouble || !self.open_now() {
            if flat(place.at, at) < 30.0 && !self.shut
                && let Some(why) = self.not_now(h)
            {
                self.hud.prompt = Some((place.name.into(), why.into()));
                // Where Crane will stand somebody can wait for him.
                if flat(place.host.0, at) < TALK_AT && !trouble && self.game.hour().is_some_and(|h| (6..22).contains(&h)) && !self.game.in_vehicle(h) && self.game.wanted(h) == 0 {
                    self.hud.prompt = Some((place.name.into(), t("Wait until 22:00").into()));
                    self.hud.wants = Wants::Use;
                    if input.presses.contains(&Press::Use)
                        && let Some(hour) = self.game.hour()
                    {
                        self.log.push(format!("waits from {hour}:00 until ten"));
                        self.waiting = Some((22 - hour) * 60);
                    }
                }
            }
            return;
        }
        // The cage stands long before the player is there. Far away the ground is not loaded yet.
        if self.game.ground([place.at[0], place.at[1], place.at[2] + 1.5]).is_none_or(|z| (z - place.at[2]).abs() > 1.0) {
            return;
        }
        if self.stage.warm(&mut self.game, 0.25) && self.stage.raise(&mut self.game, place.at, place.door, Some(place)) {
            self.venue = Some(i);
            self.greeted = false;
            self.trouble = 0.0;
            self.mode = Mode::Open;
            self.log.push(format!("{}: the cage goes up, the player is {:.0} m away", place.name, flat(place.at, at)));
        }
    }

    /// The cage stands and nobody is bothered: walk up, talk to Crane, or walk past.
    fn standing(&mut self, dt: f32, input: &Input) {
        self.stage.hold(&mut self.game, dt);
        if self.caged && self.stage.bare_hands(&mut self.game, dt) {
            self.note(t("Bare hands only."), 2.0);
        }
        let lost = self.stage.work(&mut self.game, dt);
        if self.side {
            self.strangers(dt, input, lost);
        } else {
            self.next_strangers(dt);
        }
        if let Some(page) = self.ringside.clone() {
            self.ring_menu(page, input, dt);
            if self.mode != Mode::Open && !self.side {
                return;
            }
        }
        let use_it = input.presses.contains(&Press::Use) && matches!(self.hud.wants, Wants::Use | Wants::Both);
        let own = input.presses.contains(&Press::Own) && self.hud.wants == Wants::Both;
        self.slow -= dt;
        if self.slow > 0.0 && !use_it && !own {
            return;
        }
        self.slow = 0.2;
        if self.ringside.is_none() {
            self.hud.prompt = None;
            self.hud.wants = Wants::Nothing;
        }
        let me = self.game.player().and_then(|h| self.game.position(h).map(|p| (h, p)));
        let (Some((h, at)), Some(ring)) = (me, self.stage.ring) else {
            self.trouble += 0.2;
            if self.trouble > 1.0 {
                self.finish("no player");
            }
            return;
        };
        let away = flat(ring.centre, at);
        self.away = away;
        self.stage.lit = away < 90.0 && self.dark();
        self.sound.mix(|m| {
            m.on = true;
            m.near = (1.0 - (away - 8.0) / 45.0).clamp(0.0, 1.0);
        });
        if self.game.dead(h) || self.game.faded() || self.game.on_mission() {
            self.trouble += 0.2;
            if self.trouble > 0.6 {
                self.finish("the player is busy elsewhere");
            }
            return;
        }
        self.trouble = 0.0;
        // Around the cage nobody draws, and nobody calls the police over a fight. Who brings stars along keeps them.
        self.caged = away < if self.caged { PEACE + 2.0 } else { PEACE };
        // With the police at the cage nobody boxes. The next two come when the stars are gone.
        if away < 60.0 && self.game.wanted(h) > 0 {
            if self.side {
                let bet = self.career.open_bet > 0;
                self.log.push("the police are at the cage: the two of them walk out".into());
                self.no_strangers(8.0);
                self.ringside = None;
                (self.hud.menu, self.hud.wants) = (None, Wants::Nothing);
                self.note(if bet { t("Cops. The fight is off, your money goes back.") } else { t("Cops. The fight is off until you lose them.") }, 6.0);
            }
            self.side_wait = self.side_wait.max(8.0);
        }
        if !self.caged {
            self.stage.law_back(&mut self.game);
        } else if self.stage.lawful() && self.game.wanted(h) == 0 {
            self.stage.enter(&mut self.game);
        }
        if away > if self.venue.is_some() { GONE_AT } else { 60.0 } {
            self.finish("the player is far away");
            self.goodbye();
            return;
        }
        if !self.open_now() {
            self.finish("closing time");
            if away < 40.0 {
                self.banner(t("Closing time"), t("Back at 22:00."), 5.0);
            }
            return;
        }
        if away < 40.0 && !std::mem::replace(&mut self.hinted, true) {
            self.note(t("Want to fight or bet? Talk to Crane."), 6.0);
        }
        if away > ring.inner + 6.5 || (ring.centre[2] - at[2]).abs() > 4.0 {
            return;
        }
        if self.ringside.is_some() {
            return;
        }
        let name = self.venue.map_or("Cage Nights", |i| self.places[i].name);
        if self.at_doctor(h, at) {
            let fee = self.career.doctor_fee(&self.me());
            self.hud.prompt = Some((t("Doctor").into(), tr!("Get patched up   ${1}", fee)));
            self.hud.wants = Wants::Use;
            if use_it {
                self.treat();
            }
            return;
        }
        let near = self.by_crane(at);
        if let Some(why) = self.not_now(h) {
            if near {
                self.hud.prompt = Some((name.into(), why.into()));
            }
            return;
        }
        let open = self.bets_on().map(|two| two.map(|i| fighters()[i].name.as_str()));
        if !near {
            if let Some([a, b]) = open {
                self.hud.prompt = Some((format!("{a}  vs  {b}"), t("Bets are open. Crane takes them.").into()));
            }
            return;
        }
        if open.is_none() && !self.running() {
            self.hud.prompt = Some(("Crane".into(), t("Talk").into()));
            self.hud.wants = Wants::Use;
            if use_it {
                self.step_up();
            }
            return;
        }
        let bets = open.is_some();
        self.hud.prompt = Some((self.on_offer(), if bets { t("Bet") } else { t("Skip fight") }.into()));
        self.hud.wants = Wants::Both;
        if own {
            self.fight_instead();
        } else if use_it && bets {
            self.ask(Page::Ringside);
        } else if use_it {
            self.skip();
        }
    }

    /// The line over Crane's two buttons: who boxes, or where the player's money is.
    pub fn on_offer(&self) -> String {
        match &self.card {
            Some(Card::Opener { a, b, on, stake }) if *stake > 0 => tr!("${1} on {2}", stake, fighters()[if *on == Side::A { *a } else { *b }].name),
            Some(Card::Opener { a, b, .. }) => format!("{}  vs  {}", fighters()[*a].name, fighters()[*b].name),
            _ => "Crane".into(),
        }
    }

    fn skip(&mut self) {
        self.decide();
        if let Mode::After { t, .. } = &mut self.mode {
            *t = 3.0;
        }
    }

    /// The two strangers, as long as money can be put on one of them.
    fn bets_on(&self) -> Option<[usize; 2]> {
        match (&self.card, &self.mode) {
            (Some(Card::Opener { a, b, .. }), Mode::WalkIn { .. } | Mode::Intro { .. }) if self.side && self.career.open_bet == 0 && self.bets > 0.0 => Some([*a, *b]),
            _ => None,
        }
    }

    #[cfg(test)]
    pub fn crane_spot(&self) -> Option<crate::logic::ring::V3> {
        self.venue.map(|i| self.places[i].host.0)
    }

    /// Close enough to Crane for a word. Wherever there is no Crane, the cage itself is the place.
    fn by_crane(&mut self, at: crate::logic::ring::V3) -> bool {
        match (self.stage.crane(&mut self.game).or(self.venue.map(|i| self.places[i].host.0)), self.stage.ring) {
            (Some(c), _) => flat(c, at) < TALK_AT && (c[2] - at[2]).abs() < 2.5,
            (None, Some(ring)) => flat(ring.centre, at) < ring.inner + 6.5,
            _ => false,
        }
    }

    /// The sign over Crane's head, whenever he can be talked to.
    fn sign(&mut self) {
        self.hud.crane = None;
        self.hud.tags.clear();
        if self.running() && self.away < RINGSIDE {
            let me = self.game.player().and_then(|h| self.game.position(h));
            for (slot, who) in self.card.as_ref().map_or([None; 2], Card::slots).into_iter().enumerate() {
                let Some((who, at)) = who.zip(self.stage.body(slot).and_then(|h| self.game.position(h))) else { continue };
                if let Some(p) = self.game.on_screen([at[0], at[1], at[2] + 1.1]) {
                    self.hud.tags.push((fighters()[who].name.clone(), p, me.map_or(10.0, |m| flat(m, at)), slot == 1));
                }
            }
        }
        // Among four it helps to know who is who, and who is after you.
        if self.mode == Mode::Four && let (Some(card), Some(f)) = (&self.card, &self.fray) {
            let all: Vec<_> = card.bodies().into_iter().filter(|b| !f.m[b.0].out).map(|(slot, who)| (slot, who, f.m[slot].foe == Some(0))).collect();
            for (slot, who, after) in all {
                let Some(at) = self.stage.body(slot).and_then(|h| self.game.position(h)) else { continue };
                if let Some(p) = self.game.on_screen([at[0], at[1], at[2] + 1.1]) {
                    self.hud.tags.push((fighters()[who].name.clone(), p, 6.0, after));
                }
            }
        }
        if !self.stage.up() || !(self.mode == Mode::Open || self.side || self.running()) || self.hud.menu.is_some() || self.away > 60.0 {
            return;
        }
        if let Some(c) = self.stage.crane(&mut self.game) {
            let me = self.game.player().and_then(|h| self.game.position(h));
            let far = me.map_or(self.away, |m| flat(m, c));
            self.hud.crane = self.game.on_screen([c[0], c[1], c[2] + 1.15]).map(|p| (p, far));
        }
    }

    fn ask(&mut self, page: Page) {
        (self.pick, self.menu_for) = (0, 0.0);
        self.cash = self.game.cash();
        self.ringside = Some(page);
    }

    fn no_more_bets(&mut self) {
        if self.ringside.take().is_some() {
            self.hud.menu = None;
            self.hud.wants = Wants::Nothing;
        }
    }

    /// Two others are about to box or box already, and nobody has won yet.
    fn running(&self) -> bool {
        matches!(self.card, Some(Card::Opener { .. })) && matches!(self.mode, Mode::WalkIn { .. } | Mode::Intro { .. } | Mode::Fight) && self.bout.as_ref().is_none_or(|b| b.over().is_none())
    }

    /// The rest of the bout in no time. Who has more left wins more often, and the bet counts like any other.
    fn decide(&mut self) {
        let left = self.bout.as_ref().map_or([1.0, 1.0], |b| [0, 1].map(|i| (b.c[i].hp / b.c[i].max).max(0.02)));
        let [a, b] = left.map(|v| v * v);
        let odds = match &self.card {
            Some(Card::Opener { a, b, .. }) => self.career.chance(&fighters()[*a].id, &fighters()[*b].id),
            _ => 0.5,
        };
        let (a, b) = (a * odds, b * (1.0 - odds));
        let end = End::Win(if self.rng.chance(a / (a + b)) { Side::A } else { Side::B }, How::Points);
        self.log.push(format!("skipped at {left:.2?}"));
        self.no_more_bets();
        let hush = self.talk.cut();
        self.say(hush);
        let (name, stake) = match (&self.card, end) {
            (Some(Card::Opener { a, b, stake, .. }), End::Win(w, _)) => (&fighters()[if w == Side::A { *a } else { *b }].name, *stake),
            _ => return,
        };
        self.stage.live = false;
        self.bout = None;
        self.last_end = Some(end);
        self.settle(end);
        // With money on it there is a card of its own.
        if stake == 0 {
            self.note(tr!("{1} wins.", name), 5.0);
        }
    }

    /// Out with the two, in with the player.
    fn fight_instead(&mut self) {
        if self.career.open_bet > 0 {
            self.decide();
        }
        self.no_more_bets();
        if self.side {
            self.step_up();
        } else {
            // The way every bout ends that leads back to Crane.
            self.mode = Mode::After { t: 0.0, next: Some(Page::Main) };
        }
    }

    /// Crane takes bets on the two who are about to box. They stay where they are meanwhile.
    fn ring_menu(&mut self, page: Page, input: &Input, dt: f32) {
        let near = self.game.player().and_then(|h| self.game.position(h)).is_some_and(|at| self.stage.crane(&mut self.game).is_none_or(|c| flat(c, at) < TALK_AT + 3.0));
        let Some(two) = self.bets_on().filter(|_| near) else {
            self.no_more_bets();
            return;
        };
        self.bets = self.bets.max(5.0);
        self.menu_for += dt;
        let mut view = self.items(&page);
        let n = view.items.len().max(1);
        for p in &input.presses {
            match p {
                Press::Use | Press::Back if self.menu_for < MENU_REST => {}
                Press::Up => self.pick = (self.pick + n - 1) % n,
                Press::Down => self.pick = (self.pick + 1) % n,
                Press::Own => {}
                Press::Back => {
                    if matches!(page, Page::RingStake(_)) { self.ask(Page::Ringside) } else { self.no_more_bets() }
                    return;
                }
                Press::Use => {
                    self.log.push(format!("menu {page:?}: {}", view.items[self.pick.min(n - 1)].0));
                    match (page, self.pick) {
                        (Page::Ringside, 0) => self.ask(Page::RingStake(Side::A)),
                        (Page::Ringside, 1) => self.ask(Page::RingStake(Side::B)),
                        (Page::Ringside, 2) => {
                            self.no_more_bets();
                            self.step_up();
                        }
                        (Page::RingStake(side), k) if k + 1 < STAKES.len() => {
                            let sum = STAKES[k + 1];
                            if self.take(sum) {
                                if let Some(Card::Opener { on, stake, .. }) = self.card.as_mut() {
                                    (*on, *stake) = (side, sum);
                                }
                                self.no_more_bets();
                                self.note(tr!("${1} on {2}. Watch the fight.", sum, fighters()[two[side.i()]].name), 5.0);
                            }
                        }
                        (Page::RingStake(_), _) => self.ask(Page::Ringside),
                        _ => self.no_more_bets(),
                    }
                    return;
                }
            }
        }
        view.at = self.pick.min(n - 1);
        self.hud.menu = Some(view);
        self.hud.prompt = None;
        self.hud.wants = Wants::Menu;
    }

    fn dark(&mut self) -> bool {
        self.game.hour().is_some_and(|h| !(7..20).contains(&h))
    }

    /// Nobody has to ask for a fight: two strangers box as soon as the place is ready.
    fn next_strangers(&mut self, dt: f32) {
        if self.venue.is_none() || self.away > 80.0 || self.stage.busy() || self.stage.ring.is_none() {
            return;
        }
        self.side_wait -= dt;
        // Never while the player is in the cage: the door would shut behind them.
        if self.stage.inside(&mut self.game, -0.6) != Some(false) {
            self.side_wait = self.side_wait.max(1.5);
            if self.note_for <= 0.0 {
                self.note(t("Step out of the cage. The next two are waiting."), 0.5);
            }
            return;
        }
        if self.side_wait > 0.0 {
            return;
        }
        let a = self.opponent(&[]);
        let b = self.opponent(&[a]);
        self.side = true;
        self.bets = BETTING;
        self.begin(Card::Opener { a, b, on: Side::A, stake: 0 });
    }

    fn strangers(&mut self, dt: f32, input: &Input, lost: Option<usize>) {
        match self.mode.clone() {
            Mode::CallIn { t, swaps } => self.calling(t + dt, swaps, lost),
            Mode::WalkIn { t, there } => self.walk_in(t + dt, there, dt),
            Mode::Intro { t, spoke } => {
                // The bell waits for the bets, as long as somebody is there to place one.
                self.bets -= dt;
                let open = self.away < RINGSIDE && self.bets > 0.0 && self.career.open_bet == 0;
                self.intro(if open { (t + dt).min(1.5) } else { t + dt }, spoke);
            }
            Mode::Fight => {
                self.no_more_bets();
                self.fight(dt, input);
            }
            Mode::After { t, .. } if t > dt => self.mode = Mode::After { t: t - dt, next: None },
            Mode::After { .. } => self.no_strangers(8.0),
            _ => self.no_strangers(14.0),
        }
    }

    /// The two walk out, and the cage is free.
    fn no_strangers(&mut self, wait: f32) {
        self.side_wait = wait;
        self.no_more_bets();
        if !std::mem::take(&mut self.side) {
            return;
        }
        self.refund();
        self.bout = None;
        self.card = None;
        self.mode = Mode::Open;
        self.stage.live = false;
        for slot in 0..2 {
            self.stage.send_out(&mut self.game, slot);
        }
        let hush = self.talk.cut();
        self.say(hush);
        (self.hud.fight, self.hud.count) = (None, None);
    }

    fn step_up(&mut self) {
        // Nobody is sent home because the player opens a menu. That happens when they pick a fight.
        if self.side && self.career.open_bet == 0 && self.running() {
            self.no_more_bets();
            self.stage.hold_up(&mut self.game);
            self.side = false;
            self.parked = Some((self.mode.clone(), self.card.take(), self.bout.take(), self.bets));
            self.log.push("the two wait while the player looks around at Crane's".into());
        } else {
            self.no_strangers(20.0);
        }
        self.stage.enter(&mut self.game);
        self.trouble = 0.0;
        self.hud.prompt = None;
        self.show(Page::Main);
        if !std::mem::replace(&mut self.greeted, true) {
            self.career.nights += 1;
            self.dirty = true;
            let place = self.venue.map_or("wherever you want it", |i| self.places[i].name);
            self.log.push(format!("evening {} at {place}, {:?}", self.career.nights, self.stage.ring));
            self.banner(self.venue.map_or("Cage Nights", |i| self.places[i].name), self.venue.map_or(t("Your ground. Our rules."), |i| t(self.places[i].line)), 4.0);
            self.talk.clear();
            self.announce("welcome");
        }
    }

    /// From ten at night to six in the morning.
    fn open_now(&mut self) -> bool {
        #[cfg(feature = "auto")]
        if self.auto.no_cage {
            return false;
        }
        !self.stormed && (self.set.any_hour || self.game.hour().is_some_and(|h| !(6..22).contains(&h)))
    }

    /// Whether the player sees the world, and has for a moment.
    fn seen(&mut self, dt: f32) -> bool {
        if self.game.covered() {
            self.in_view = 0.0;
        } else if self.in_view < SETTLED {
            self.in_view = if self.game.own_view() { self.in_view + dt } else { 0.0 };
        }
        self.in_view >= SETTLED
    }

    fn not_now(&mut self, h: crate::game::Handle) -> Option<&'static str> {
        if self.game.dead(h) || self.game.faded() {
            Some(t("Not now."))
        } else if !self.open_now() {
            // Before anything the player could do something about: leaving the car would not open the place.
            Some(if self.stormed { t("The police were here. Nothing more tonight.") } else { t("Closed. Fights from 22:00 to 6:00.") })
        } else if self.game.in_vehicle(h) {
            Some(t("Get out of the vehicle first."))
        } else if self.game.wanted(h) > 0 {
            Some(t("Lose the cops first."))
        } else if self.game.on_mission() {
            Some(t("Finish what you are doing first."))
        } else {
            None
        }
    }

    /// The cage comes to the player.
    fn bring(&mut self) {
        let Some(h) = self.game.player() else { return };
        if let Some(why) = self.not_now(h) {
            self.note(why, 4.0);
            return;
        }
        let Some(at) = self.game.position(h) else { return };
        if self.game.indoors(h) {
            // A hall will do when it is high and wide enough: the ground is looked at like outside.
            self.log.push("looks for room indoors".into());
        }
        self.note(t("Looking for level ground..."), 5.0);
        // Never on top of the player: they walk in.
        let spots = candidates(at, 30.0).into_iter().filter(|s| flat(*s, at) > 9.0).collect();
        self.search = Some(Search { spots, at: 0 });
    }

    /// A few spots per frame.
    fn searching(&mut self) {
        let Some(mut s) = self.search.take() else { return };
        for _ in 0..3 {
            let Some(spot) = s.spots.get(s.at).copied() else {
                self.note(t("No level ground here. Try a few steps further."), 5.0);
                return;
            };
            s.at += 1;
            if let Some(z) = self.level(spot) {
                self.log.push(format!("level ground at {:.1} {:.1} {z:.1}, spot {} of {}", spot[0], spot[1], s.at, s.spots.len()));
                self.ready = Some([spot[0], spot[1], z]);
                return;
            }
        }
        self.search = Some(s);
    }

    /// Height of the ground when the whole place is flat and free above.
    fn level(&mut self, spot: V3) -> Option<f32> {
        let z = self.game.ground([spot[0], spot[1], spot[2] + 2.0])?;
        if (z - spot[2]).abs() > 3.0 {
            return None;
        }
        let ring = Ring { centre: [spot[0], spot[1], z], inner: 4.5, door: 0.0 };
        let mut heights = vec![Some(z)];
        for (radius, n) in [(2.5, 5), (5.0, 8), (7.0, 8)] {
            for k in 0..n {
                let p = ring.at(std::f32::consts::TAU * k as f32 / n as f32, radius);
                let low = self.game.ground([p[0], p[1], z + 1.2]);
                let high = self.game.ground([p[0], p[1], z + 5.0]);
                // Something stands there when the two do not agree.
                let (Some(a), Some(b)) = (low, high) else { return None };
                if (a - b).abs() > 0.15 || (a - z).abs() > 0.6 {
                    return None;
                }
                heights.push(low);
            }
        }
        spread(&heights).filter(|s| *s < 0.45).map(|_| z)
    }

    fn open(&mut self, centre: V3) {
        let at = self.game.player().and_then(|h| self.game.position(h));
        let door = at.map_or(0.0, |p| crate::logic::ring::angle(p[1] - centre[1], p[0] - centre[0]));
        self.venue = None;
        if !self.stage.raise(&mut self.game, centre, door, None) {
            self.note(t("Not now."), 3.0);
            return;
        }
        self.greeted = false;
        self.step_up();
    }

    // --- the evening ---

    fn show(&mut self, page: Page) {
        if page == Page::Main {
            self.night = None;
            self.extra = 0;
        }
        self.pick = 0;
        self.menu_for = 0.0;
        self.cash = self.game.cash();
        self.mode = Mode::Menu(page);
    }

    /// Something that ends the evening at once, whoever is ahead.
    fn broken(&mut self, dt: f32) -> Option<&'static str> {
        let Some(h) = self.game.player() else {
            self.trouble += dt;
            return (self.trouble > 1.0).then_some("no player");
        };
        let why = if self.game.dead(h) {
            // The bout itself notices this first; elsewhere it ends the evening here.
            "the player died"
        } else if self.game.faded() {
            "the screen went dark"
        } else if self.game.in_vehicle(h) {
            "the player is in a vehicle"
        } else if self.game.on_mission() {
            "a mission started"
        } else if self.game.wanted(h) > 0 {
            "the police are here"
        } else {
            self.trouble = 0.0;
            return None;
        };
        self.trouble += dt;
        (self.trouble > 0.6).then_some(why)
    }

    fn evening(&mut self, dt: f32, input: &Input) {
        if self.mode == Mode::Open || self.side {
            self.standing(dt, input);
            return;
        }
        if let Mode::Raid { t } = self.mode {
            self.raided(t + dt, dt);
            return;
        }
        self.away = 0.0;
        self.stage.lit = self.dark();
        if self.stage.bare_hands(&mut self.game, dt)
        {
            self.note(t("Bare hands only."), 2.0);
        }
        if let Some(why) = self.broken(dt) {
            // The cage can stay when only the player is unwelcome.
            if self.venue.is_some() && matches!(why, "the player is in a vehicle" | "the police are here") {
                self.step_away(why, true);
            } else {
                self.finish(why);
            }
            return;
        }
        let far = {
            let at = self.game.player().and_then(|h| self.game.position(h));
            at.zip(self.stage.ring).is_some_and(|(p, r)| flat(p, r.centre) > 45.0)
        };
        if far {
            self.walked_off();
            return;
        }
        self.stage.hold(&mut self.game, dt);
        let lost = self.stage.work(&mut self.game, dt);
        self.atmosphere();
        // A bet made at the big menu: Crane can be asked during the bout as well.
        self.crane_near = self.running() && self.game.player().and_then(|h| self.game.position(h)).is_some_and(|at| self.by_crane(at));
        if self.crane_near && self.hud.wants == Wants::Both {
            if input.presses.contains(&Press::Own) {
                self.fight_instead();
            } else if input.presses.contains(&Press::Use) {
                self.skip();
            }
        }
        match self.mode.clone() {
            Mode::Idle | Mode::Open | Mode::Raid { .. } => self.finish("nothing left to do"),
            // A bout or a gauntlet that runs is finished, but nothing new starts after six.
            Mode::Menu(page) if page != Page::Next && !self.open_now() => {
                self.finish("closing time");
                self.banner(t("Closing time"), t("Back at 22:00."), 5.0);
            }
            Mode::Menu(page) => self.menu(page, input, dt),
            Mode::CallIn { t, swaps } => self.calling(t + dt, swaps, lost),
            Mode::WalkIn { t, there } => self.walk_in(t + dt, there, dt),
            Mode::Intro { t, spoke } => self.intro(t + dt, spoke),
            Mode::Ready { t } => self.ready(t, t + dt),
            Mode::Fight => self.fight(dt, input),
            Mode::Four => self.four(dt),
            Mode::After { t, next } => {
                if t > dt {
                    self.mode = Mode::After { t: t - dt, next };
                } else {
                    if let Some(page) = next {
                        self.stage.let_go(&mut self.game);
                        self.stage.for_four(&mut self.game, false);
                        for slot in 0..MEN {
                            self.stage.send_out(&mut self.game, slot);
                        }
                        self.stage.swing_gate(true);
                        self.bout = None;
                        self.card = None;
                        self.hud.fight = None;
                        match page {
                            Page::Go => self.next_in_gauntlet(),
                            Page::Card => self.next_on_card(),
                            _ => self.show(page),
                        }
                    } else {
                        self.step_away("the bout is over", false);
                    }
                }
            }
        }
    }

    fn atmosphere(&mut self) {
        self.sound.mix(|m| {
            m.on = true;
            m.near = 1.0;
        });
    }

    /// Walking away settles an opener by who is ahead; any other open bet goes back.
    fn walked_off(&mut self) {
        if let (Some(Card::Opener { on, .. }), Some(b), Mode::Fight) = (&self.card, &self.bout, &self.mode) {
            let (mine, other) = (b.points(*on), b.points(on.other()));
            let end = if mine > other { End::Win(*on, How::Points) } else { End::Win(on.other(), How::Points) };
            self.settle(end);
        }
        self.step_away("the player walked away", true);
    }

    /// Bets, bout and fighters are settled and gone; the cage stays open for the next talk with Crane.
    /// Back from the menu without a fight: the two go on where they were.
    fn go_on(&mut self) -> bool {
        let Some((mode, card, bout, bets)) = self.parked.take() else { return false };
        if self.stage.body(0).is_none() || self.stage.body(1).is_none() {
            return false;
        }
        self.settle_up();
        self.stage.let_go(&mut self.game);
        self.stage.back_to_it();
        (self.mode, self.card, self.bout, self.bets, self.side) = (mode, card, bout, bets.max(4.0), true);
        self.hud = Hud { note: self.hud.note.take(), speech: self.hud.speech.take(), ..Hud::default() };
        self.log.push("the two go on".into());
        self.slow = 0.3;
        self.save();
        true
    }

    fn step_away(&mut self, why: &str, hush: bool) {
        self.parked = None;
        self.settle_up();
        self.stage.leave(&mut self.game);
        self.mode = Mode::Open;
        if hush {
            let hush = self.talk.clear();
            self.say(Some(hush));
        }
        self.hud = Hud { banner: self.hud.banner.take(), note: self.hud.note.take(), speech: self.hud.speech.take(), ..Hud::default() };
        self.log.push(format!("back to the open cage: {why}. {}. {}", self.stage.count(), self.commands()));
        self.slow = 0.3;
        self.save();
    }

    fn settle_up(&mut self) {
        self.ringside = None;
        // Nobody has money on strangers, and nobody needs to hear that they stopped.
        if std::mem::take(&mut self.side) {
            self.bout = None;
            self.card = None;
            self.stage.live = false;
        }
        self.side_wait = 3.0;
        if let Some(b) = self.bout.as_mut()
            && b.over().is_none()
        {
            b.stop("called off");
            self.last_end = b.over();
            self.sum_up();
        }
        self.refund();
        self.bout = None;
        self.fray = None;
        self.card = None;
        self.night = None;
        self.extra = 0;
        self.raid = None;
        self.run = Run::default();
    }

    /// The only way the cage goes away.
    pub fn finish(&mut self, why: &str) {
        self.parked = None;
        self.settle_up();
        let before = self.stage.count();
        self.stage.strike_down(&mut self.game);
        self.mode = Mode::Idle;
        self.venue = None;
        self.hinted = false;
        self.side_wait = 3.0;
        self.search = None;
        self.ready = None;
        let hush = self.talk.clear();
        self.say(Some(hush));
        self.hud = Hud { banner: self.hud.banner.take(), ..Hud::default() };
        self.sound.mix(|m| m.on = false);
        self.log.push(format!("the cage goes away: {why}. Taken down: {before}. {}", self.commands()));
        self.slow = 1.5;
        self.save();
    }

    fn commands(&self) -> String {
        format!("failed commands {:?}, stopped values {:?}", self.game.failed, self.game.refused)
    }

    /// The mod is being switched off.
    pub fn close(&mut self) {
        self.closed = true;
        if let Some((h, _)) = self.limping.take() {
            self.game.limp(h, 0.0);
        }
        self.finish("the mod was switched off");
        self.log.extend(self.shirt.put_on(&mut self.game));
        for id in &mut self.blips {
            if let Some(id) = id.take() {
                self.game.remove_blip(id);
            }
        }
        self.save();
    }

    fn items(&mut self, page: &Page) -> MenuView {
        let me = self.me();
        let c = &self.career;
        let rung = if c.champion { t("Champion") } else { t(TIERS[c.tier.min(4) as usize]) };
        let row = |a: &str, b: String| (a.to_owned(), b);
        let stakes = |pay: &dyn Fn(i64) -> String| STAKES.iter().map(|s| (
                    if *s == 0 { t("No bet").into() } else { format!("${s}") },
                    if self.cash.is_some_and(|c| c < *s) { t("not enough cash").into() } else { pay(*s) },
                )).collect();
        let f = fighters();
        match page {
            Page::Main => MenuView {
                title: self.venue.map_or("Cage Nights", |i| self.places[i].name).into(),
                sub: tr!("{1}   {2}-{3}-{4}   streak {5}", rung, c.wins, c.losses, c.draws, c.streak),
                items: self.rows().into_iter().map(|r| match r {
                    Row::Night => row(t("Fight Night"), tr!("purse ${1}", c.purse())),
                    Row::Survival(false) => row(t("Survival"), tr!("{1} rounds of three   best {2}", SURVIVAL_ROUNDS, c.survival_best)),
                    Row::Survival(true) => row(t("Survival Hardcore"), tr!("no last round   best {1}", c.hardcore_best)),
                    Row::Bet => row(t("Bet on a fight"), t("two strangers, your money").into()),
                    Row::Card => row(t("Full card"), t("others first, then you").into()),
                    Row::Four => row(t("Four in the cage"), tr!("${1} each, one takes it all", self.each())),
                    Row::Records => row(t("Records"), String::new()),
                    Row::Doctor => row(t("Doctor"), tr!("you are hurt   ${1}", c.doctor_fee(&me))),
                    Row::Leave => row(t("Leave"), String::new()),
                }).collect(),
                ..MenuView::default()
            },
            Page::Late => MenuView {
                title: t("They want more").into(),
                sub: tr!("Fight {1} of {2} after the card. Half the purse, no bets.", self.extra + 1, AFTER_HOURS),
                items: vec![row(t("One more"), format!("${}", c.purse() / 2)), row(t("Enough for tonight"), String::new())],
                ..MenuView::default()
            },
            Page::Stake => {
                let odds = self.last_foe.map_or(1.6, |w| c.odds(&f[w].id));
                let who = self.last_foe.map_or("?", |w| f[w].name.as_str());
                MenuView {
                    title: tr!("You vs {1}: your bet?", who),
                    sub: self.last_foe.map_or(String::new(), |w| {
                        let r = c.rival(&f[w].id);
                        let past = if r.beat_player + r.lost_to_player > 0 { tr!("   you {1} : {2} them", r.lost_to_player, r.beat_player) } else { String::new() };
                        let form = c.form(&f[w].id);
                        let hurt = if form.hurt > 0.08 { t("   still hurt") } else { "" };
                        let fit = c.fitness(&me);
                        let sore = if fit < 0.99 { tr!("   you start at {1} %", (fit * 100.0) as u32) } else { String::new() };
                        format!("{}   {}{hurt}{past}{sore}", t(&f[w].tag), form.record())
                    }),
                    items: stakes(&|s| if s == 0 { t("purse only").into() } else { tr!("pays ${1}", (s as f32 * odds) as i64) }),
                    ..MenuView::default()
                }
            }
            Page::Survival(hard) => MenuView {
                title: if *hard { t("Survival Hardcore") } else { t("Survival") }.into(),
                sub: if *hard { t("Three a round, no last round, every round harder. Lose and the pot is gone.") } else { t("Six rounds, three opponents each. Your damage stays. Lose and the pot is gone.") }.into(),
                items: vec![
                    row(t("Go in"), tr!("${1} to enter, up to ${2}{3}", fee(*hard), pot(if *hard { 8 } else { SURVIVAL_ROUNDS }, *hard), if *hard { t(" and more") } else { "" })),
                    row(t("Back"), String::new()),
                ],
                ..MenuView::default()
            },
            Page::Four => MenuView {
                title: t("Four in the cage").into(),
                sub: t("You and three others, everyone against everyone. Whoever goes down stays down.").into(),
                items: vec![row(t("Go in"), tr!("${1} in, ${2} for the last one standing", self.each(), self.each() * MEN as i64)), row(t("Back"), String::new())],
                ..MenuView::default()
            },
            Page::Go | Page::Card => MenuView::default(),
            Page::Ringside | Page::RingStake(_) => {
                let two = match &self.card {
                    Some(Card::Opener { a, b, .. }) => [*a, *b],
                    _ => [0, 0],
                };
                if let Page::RingStake(on) = page {
                    let mut items: Vec<(String, String)> = stakes(&|s| tr!("pays ${1}", (s as f32 * self.side_odds(two, *on)) as i64));
                    items.remove(0);
                    items.push(row(t("Back"), String::new()));
                    MenuView { title: tr!("Your money on {1}", f[two[on.i()]].name), sub: t("How much?").into(), items, ..MenuView::default() }
                } else {
                    MenuView {
                        title: format!("{} vs {}", f[two[0]].name, f[two[1]].name),
                        sub: t("They wait for the bell. Your money on one of them?").into(),
                        items: vec![
                            row(&tr!("Bet on {1}", f[two[0]].name), self.worth(two, Side::A)),
                            row(&tr!("Bet on {1}", f[two[1]].name), self.worth(two, Side::B)),
                            row(t(MORE), t("Fight Night, Survival, Records").into()),
                            row(t("Leave"), String::new()),
                        ],
                        ..MenuView::default()
                    }
                }
            }
            Page::Pick(a, b) => MenuView {
                title: self.night.as_ref().map_or(t("Bet on a fight").into(), |n| tr!("Fight {1} of {2}", n.all + 1 - n.left, n.all + 1)),
                sub: self.night.as_ref().map_or(t("Who wins? Your money goes on one of them.").into(), |n| tr!("You are the main event, against {1}.", f[n.foe].name)),
                items: vec![row(&f[*a].name, self.worth([*a, *b], Side::A)), row(&f[*b].name, self.worth([*a, *b], Side::B)), row(t("Back"), String::new())],
                ..MenuView::default()
            },
            Page::OpenerStake(a, b, on) => MenuView {
                title: tr!("Your money on {1}", f[if *on == Side::A { *a } else { *b }].name),
                sub: t("Walk away early and whoever is ahead wins.").into(),
                items: stakes(&|s| if s == 0 { t("just watch").into() } else { tr!("pays ${1}", (s as f32 * self.side_odds([*a, *b], *on)) as i64) }),
                ..MenuView::default()
            },
            Page::Records => MenuView {
                title: t("Records").into(),
                sub: tr!("{1} nights, {2} by knockout, best streak {3}", c.nights, c.knockouts, c.best_streak),
                items: {
                    let mut v = vec![row(t("Rung"), tr!("{1}, see the way up", rung)), row(t("Earned"), format!("${}", c.earned)), row(t("Title defences"), c.defences.to_string()), row(&tr!("Season {1}", c.season.number), tr!("night {1} of {2}   {3}-{4}", (c.season.nights + 1).min(SEASON), SEASON, c.season.wins, c.season.losses)), row(t("Fighters"), t("who wins, who loses").into())];
                    let mut known: Vec<_> = f.iter().map(|x| (x, c.rival(&x.id))).filter(|(_, r)| r.beat_player + r.lost_to_player > 0).collect();
                    known.sort_by_key(|(_, r)| std::cmp::Reverse(r.beat_player + r.lost_to_player));
                    v.extend(known.iter().take(5).map(|(x, r)| row(&x.name, tr!("you {1} : {2} them", r.lost_to_player, r.beat_player))));
                    v
                },
                ..MenuView::default()
            },
            Page::Ladder => {
                let name = |r: usize| c.gates.get(r).and_then(|id| f.iter().find(|x| x.id == *id)).map_or("?", |x| x.name.as_str());
                let tier = c.tier.min(4) as usize;
                let mut items: Vec<_> = (0..4).map(|r| row(t(TIERS[r + 1]), if c.champion || r < tier { tr!("{1}, beaten", name(r)) } else if r == tier && c.wins_to_gate() > 0 { tr!("{1}, after {2} more", name(r), c.wins_to_gate()) } else if r == tier { tr!("{1} is waiting", name(r)) } else { name(r).into() })).collect();
                items.push(row(t("Champion"), if c.champion { t("You").into() } else { tr!("{1} has the belt", name(4)) }));
                items.push(row(t("Back"), String::new()));
                MenuView { title: t("The way up").into(), sub: t("Who stands in the door of each rung. Nobody gets past without a fight.").into(), items, ..MenuView::default() }
            }
            Page::Cast => {
                let mut known: Vec<_> = f.iter().map(|x| (x, c.form(&x.id))).filter(|(_, r)| r.wins + r.losses + r.draws > 0).collect();
                known.sort_by(|a, b| b.1.strength().total_cmp(&a.1.strength()).then(b.1.wins.cmp(&a.1.wins)));
                MenuView {
                    title: t("Fighters").into(),
                    sub: if known.is_empty() { t("Nobody has boxed yet.") } else { t("Wins, losses, draws. The best come first.") }.into(),
                    items: known.iter().take(9).map(|(x, r)| row(&x.name, format!("{}{}", r.record(), if r.hurt > 0.08 { t("   still hurt") } else { "" })))
                        .chain([row(t("Back"), String::new())]).collect(),
                    ..MenuView::default()
                }
            }
            Page::Next => MenuView {
                title: tr!("{1}: round {2} cleared", self.run.name(), self.run.cleared()),
                sub: tr!("You have {1} % left.", (self.run.hp / PLAYER_HP * 100.0) as u32),
                items: vec![
                    row(&tr!("Round {1}", self.run.cleared() + 1), tr!("pot becomes ${1}", pot(self.run.cleared() + 1, self.run.hard))),
                    row(t("Take the money"), format!("${}", pot(self.run.cleared(), self.run.hard))),
                ],
                ..MenuView::default()
            },
        }
    }

    fn menu(&mut self, page: Page, input: &Input, dt: f32) {
        self.menu_for += dt;
        let mut view = self.items(&page);
        let n = view.items.len().max(1);
        for p in &input.presses {
            match p {
                Press::Own => {}
                Press::Use | Press::Back if self.menu_for < MENU_REST => {}
                Press::Up => self.pick = (self.pick + n - 1) % n,
                Press::Down => self.pick = (self.pick + 1) % n,
                Press::Use => {
                    self.log.push(format!("menu {page:?}: {}", view.items.get(self.pick).map_or("", |i| i.0.as_str())));
                    self.chosen(page);
                    return;
                }
                Press::Back => {
                    match page {
                        Page::Main | Page::Late => self.left(),
                        Page::Next => self.cash_out(),
                        _ => self.show(Page::Main),
                    }
                    return;
                }
            }
        }
        view.at = self.pick.min(n - 1);
        self.hud.menu = Some(view);
    }

    fn chosen(&mut self, page: Page) {
        match (page, self.pick) {
            (Page::Main, n) => match self.rows().get(n).copied().unwrap_or(Row::Leave) {
                Row::Night => {
                    self.last_foe = Some(self.challenger());
                    self.show(Page::Stake);
                }
                Row::Survival(hard) => self.show(Page::Survival(hard)),
                Row::Bet => {
                    let a = self.opponent(&[]);
                    let b = self.opponent(&[a]);
                    self.show(Page::Pick(a, b));
                }
                Row::Card => {
                    self.night = Some(Night { foe: self.challenger(), left: self.set.before.clamp(1, 3), all: self.set.before.clamp(1, 3) });
                    self.next_on_card();
                }
                Row::Four => self.show(Page::Four),
                Row::Records => self.show(Page::Records),
                Row::Doctor => {
                    self.treat();
                    self.show(Page::Main);
                }
                Row::Leave => self.left(),
            },
            (Page::Records, 0) => self.show(Page::Ladder),
            (Page::Records, 4) => self.show(Page::Cast),
            (Page::Ladder, _) => self.show(Page::Records),
            (Page::Four, 0) => {
                let each = self.each();
                if self.take(each) {
                    let a = self.opponent(&[]);
                    let b = self.opponent(&[a]);
                    let c = self.opponent(&[a, b]);
                    self.begin(Card::Four { who: [a, b, c], each });
                }
            }
            (Page::Late, 0) => {
                self.extra += 1;
                let who = self.challenger();
                self.promised = self.promised.filter(|p| *p != who);
                self.last_foe = Some(who);
                self.begin(Card::Main { who, stake: 0, odds: 1.0 });
            }
            (Page::Late, _) => self.left(),
            (Page::Stake, n) => {
                let (Some(who), Some(stake)) = (self.last_foe, STAKES.get(n).copied()) else { return };
                let odds = self.career.odds(&fighters()[who].id);
                if self.take(stake) {
                    self.promised = self.promised.filter(|p| *p != who);
                    self.begin(Card::Main { who, stake, odds });
                }
            }
            (Page::Survival(hard), 0) => {
                if self.take(fee(hard)) {
                    self.run = Run { beaten: 0, hp: PLAYER_HP, hard, met: Vec::new() };
                    self.next_in_gauntlet();
                }
            }
            (Page::Pick(a, b), n) if n < 2 => self.show(Page::OpenerStake(a, b, if n == 0 { Side::A } else { Side::B })),
            (Page::OpenerStake(a, b, on), n) => {
                let Some(stake) = STAKES.get(n).copied() else { return };
                if self.take(stake) {
                    self.begin(Card::Opener { a, b, on, stake });
                }
            }
            (Page::Next, 0) => self.next_in_gauntlet(),
            (Page::Next, _) => self.cash_out(),
            _ => self.show(Page::Main),
        }
    }

    fn left(&mut self) {
        if self.go_on() {
            return;
        }
        if self.venue.is_some() {
            self.step_away("left", true);
        } else {
            self.finish("left");
        }
    }

    /// Two others, and after them the player.
    fn next_on_card(&mut self) {
        match self.night.clone() {
            Some(Night { foe, left: 1.., .. }) => {
                let a = self.opponent(&[foe]);
                let b = self.opponent(&[foe, a]);
                self.show(Page::Pick(a, b));
            }
            Some(Night { foe, .. }) => {
                self.last_foe = Some(foe);
                self.show(Page::Stake);
            }
            None => self.show(Page::Main),
        }
    }

    /// What a win in the main event brings tonight.
    fn prize(&self) -> i64 {
        let purse = self.career.purse();
        if self.night.is_some() { (purse as f32 * FULL_CARD) as i64 } else if self.extra > 0 { purse / 2 } else { purse }
    }

    fn side_odds(&self, two: [usize; 2], on: Side) -> f32 {
        self.career.side_odds(&fighters()[two[on.i()]].id, &fighters()[two[on.other().i()]].id)
    }

    /// Record and odds, to choose by.
    fn worth(&self, two: [usize; 2], on: Side) -> String {
        format!("{}   x{:.2}", self.career.form(&fighters()[two[on.i()]].id).record(), self.side_odds(two, on))
    }

    fn next_in_gauntlet(&mut self) {
        let who = self.opponent(&[]);
        self.run.met.push(who);
        let hard = self.run.hard;
        if self.run.beaten > 0 && self.run.beaten.is_multiple_of(PER_ROUND) {
            self.announce("next_up");
        }
        // Everybody was met already: start over.
        if self.run.met.len() > 12 {
            self.run.met.drain(..6);
        }
        self.begin(Card::Gauntlet { who, hard });
    }

    /// Pays the pot and ends the run.
    fn pay_out(&mut self) -> i64 {
        let sum = pot(self.run.cleared(), self.run.hard);
        self.career.earned += sum;
        self.owe(sum);
        self.log.push(format!("{}: {} beaten, pot {sum}", self.run.name(), self.run.beaten));
        self.run = Run::default();
        self.announce("cash_out");
        sum
    }

    fn cash_out(&mut self) {
        let sum = self.pay_out();
        self.banner(format!("${sum}"), t("Take it and run."), 4.0);
        self.show(Page::Main);
    }

    /// Anybody who was not in the cage lately, by chance.
    fn opponent(&mut self, not: &[usize]) -> usize {
        let f = fighters();
        // Somebody who was promised to the player does not box for others before.
        let kept = self.promised;
        let free = |i: &usize| !not.contains(i) && Some(*i) != kept;
        let mut pool: Vec<usize> = (0..f.len()).filter(free).filter(|i| !self.career.seen.contains(&f[*i].id) && Some(*i) != self.last_foe).collect();
        if pool.is_empty() {
            pool = (0..f.len()).filter(free).collect();
        }
        pool[self.rng.below(pool.len())]
    }

    /// Voice and sex belong together, everything else about the looks is chance. `not`: what the other one looks like.
    fn dress(&mut self, who: usize, not: &[u64]) -> u64 {
        let all = fighters()[who].looks();
        let last = &self.career.seen_looks;
        // The half that was seen longest ago, or never.
        let recent = &last[last.len().saturating_sub(10)..];
        let mut pool: Vec<u64> = all.iter().map(|l| l.1).filter(|l| !not.contains(l) && !recent.contains(l) && self.career.willing(*l)).collect();
        if pool.is_empty() {
            pool = all.iter().map(|l| l.1).filter(|l| !not.contains(l)).collect();
        }
        if pool.is_empty() {
            pool = all.iter().map(|l| l.1).collect();
        }
        pool[self.rng.below(pool.len())]
    }

    fn call_in(&mut self, slot: usize, who: usize) {
        let others: Vec<u64> = (0..MEN).filter(|k| *k != slot).map(|k| self.looks[k]).collect();
        let look = self.dress(who, &others);
        self.looks[slot] = look;
        let f = &fighters()[who];
        self.career.dealt(&f.id, look, fighters().len());
        self.dirty = true;
        let name = f.looks().iter().find(|l| l.1 == look).map_or("?", |l| l.0);
        self.log.push(format!("{} comes as {name}", f.name));
        self.stage.call_in(&mut self.game, slot, look, f.hands());
    }

    fn begin(&mut self, card: Card) {
        self.log.push(format!("card: {card:?}"));
        self.stage.song = if matches!(card, Card::Gauntlet { .. }) { METAL } else { HIP_HOP };
        if self.parked.take().is_some() {
            for slot in 0..2 {
                self.stage.send_out(&mut self.game, slot);
            }
        }
        self.stage.for_four(&mut self.game, matches!(card, Card::Four { .. }));
        self.hud.menu = None;
        self.looks = [0; MEN];
        for (slot, who) in card.bodies() {
            self.call_in(slot, who);
        }
        self.card = Some(card);
        self.mode = Mode::CallIn { t: 0.0, swaps: 0 };
    }

    fn calling(&mut self, t: f32, swaps: u32, lost: Option<usize>) {
        let Some(card) = self.card.clone() else {
            self.show(Page::Main);
            return;
        };
        self.mode = Mode::CallIn { t, swaps };
        if let Some(slot) = lost {
            if swaps >= 2 {
                self.call_off("Nobody showed up.", true);
                return;
            }
            // Somebody else with another body steps in.
            let here: Vec<usize> = card.bodies().into_iter().map(|b| b.1).collect();
            // That look is not in this game, or does not load.
            let bad = self.looks[slot];
            self.career.lazy.extend([bad, bad]);
            let pool: Vec<usize> = (0..fighters().len()).filter(|i| !here.contains(i) && self.night.as_ref().is_none_or(|n| n.foe != *i)).collect();
            let who = pool[self.rng.below(pool.len())];
            self.log.push(format!("{} steps in", fighters()[who].name));
            let mut card = card;
            match (&mut card, slot) {
                (Card::Opener { a, .. }, 0) => *a = who,
                (Card::Opener { b, .. }, _) => *b = who,
                (Card::Main { who: w, .. } | Card::Gauntlet { who: w, .. }, _) => *w = who,
                (Card::Four { who: all, .. }, slot) => all[slot.clamp(1, 3) - 1] = who,
            }
            self.card = Some(card);
            self.call_in(slot, who);
            self.mode = Mode::CallIn { t, swaps: swaps + 1 };
            return;
        }
        let ready = card.bodies().iter().all(|(slot, _)| self.stage.body(*slot).is_some());
        if ready {
            self.mode = Mode::WalkIn { t: 0.0, there: 0.0 };
            if !self.side {
                self.sound.mix(|m| m.stir(0.5));
            }
            let names = self.names(&card);
            let title = if matches!(card, Card::Four { .. }) { crate::lang::t("Four in the cage").to_owned() } else { format!("{}  vs  {}", names[0], names[1]) };
            self.banner(title, self.purpose(&card), 4.0);
            let cue = match card {
                Card::Opener { .. } => "opener",
                Card::Gauntlet { .. } => "gauntlet",
                Card::Four { .. } => "main",
                Card::Main { .. } if self.career.champion || self.career.tier == 4 => "title",
                Card::Main { .. } => "main",
            };
            if !matches!(card, Card::Gauntlet { .. }) || self.run.beaten == 0 {
                self.announce(cue);
            }
        } else if t > 70.0 {
            self.call_off("Nobody showed up.", true);
        } else if t > 2.0 && !self.side {
            self.note(crate::lang::t("They are coming..."), 0.5);
        }
    }

    /// Where the player has to go before the bell: into the cage to fight, out of it to watch.
    pub fn way(&self) -> Option<bool> {
        match (&self.mode, &self.card) {
            _ if self.side => None,
            (Mode::WalkIn { .. }, Some(card)) => Some(card.with_player()),
            _ => None,
        }
    }

    /// Ends the running bout of a survival run with this result, with so many beaten before it.
    #[cfg(test)]
    pub fn end_run_with(&mut self, beaten: u32, end: End) -> u32 {
        self.run.beaten = beaten;
        self.settle(end);
        self.run.beaten
    }

    /// The clock of a round runs.
    #[cfg(test)]
    pub fn trading(&self) -> bool {
        self.bout.as_ref().is_some_and(|b| b.phase == Phase::Fight && b.over().is_none())
    }

    #[cfg(test)]
    pub fn foe_at(&mut self) -> Option<crate::logic::ring::V3> {
        self.stage.foe_at(&mut self.game)
    }

    #[cfg(test)]
    pub fn boxers(&self) -> usize {
        self.stage.count_fighters()
    }

    pub fn ring(&self) -> Option<Ring> {
        self.stage.ring
    }

    /// The door stands open. Nobody is put anywhere: the player walks, and so does everybody else.
    fn walk_in(&mut self, t: f32, there: f32, dt: f32) {
        let Some(fights) = self.card.as_ref().map(Card::with_player) else {
            self.call_off("The bout is off.", true);
            return;
        };
        let right = if fights {
            self.stage.inside(&mut self.game, 0.7) == Some(true)
        } else {
            self.stage.inside(&mut self.game, -0.6) == Some(false)
        };
        let there = if right { there + dt } else { 0.0 };
        self.mode = Mode::WalkIn { t, there };
        if there > STEPPED_IN && (self.stage.arrived() || t > 45.0) {
            self.stage.swing_gate(false);
            self.stage.line_up(&mut self.game, fights);
            if !self.side {
                self.hud.note = None;
            }
            self.mode = Mode::Intro { t: 0.0, spoke: false };
        } else if t > 180.0 {
            self.call_off(if fights { "You did not step in." } else { "The cage was not cleared." }, !fights);
        } else if !right && (!self.side || self.away < 8.0) {
            self.note(if fights { crate::lang::t("Walk through the gate, into the cage.") } else { crate::lang::t("Step out of the cage and watch.") }, 0.5);
        }
    }

    /// Three, two, one.
    fn ready(&mut self, before: f32, t: f32) {
        const STEP: f32 = 0.8;
        self.mode = Mode::Ready { t };
        if before == 0.0 || (before / STEP) as u32 != (t / STEP) as u32 {
            let left = 3 - (t / STEP) as i32;
            if left <= 0 {
                self.first_bell();
                return;
            }
            self.banner(left.to_string(), "", STEP + 0.1);
        }
    }

    fn purpose(&self, card: &Card) -> String {
        match card {
            Card::Main { .. } if self.career.champion => t("Title defence").into(),
            Card::Main { .. } if self.career.tier == 4 => t("For the belt").into(),
            Card::Main { who, .. } if self.career.is_gate(&fighters()[*who].id) => tr!("For the next rung: {1}", t(TIERS[(self.career.tier + 1).min(4) as usize])),
            Card::Main { stake: 0, .. } => tr!("Purse ${1}", self.prize()),
            Card::Main { stake, .. } => tr!("Purse ${1}, ${2} on yourself", self.prize(), stake),
            Card::Opener { stake: 0, .. } => t("The opener").into(),
            Card::Opener { stake, .. } => tr!("The opener, ${1} at risk", stake),
            Card::Four { each, .. } => tr!("The last one standing takes ${1}", each * MEN as i64),
            Card::Gauntlet { .. } => {
                let (round, k) = self.run.spot();
                tr!("{1}, round {2}, {3} of {4}", self.run.name(), round, k + 1, PER_ROUND)
            }
        }
    }

    fn run_label(&self) -> String {
        let n = self.run.beaten;
        let (round, k) = (n / PER_ROUND + 1, n % PER_ROUND + 1);
        let pot = pot(round - 1, self.run.hard);
        if pot > 0 { tr!("Round {1}   {2} of {3}   pot ${4}", round, k, PER_ROUND, pot) } else { tr!("Round {1}   {2} of {3}", round, k, PER_ROUND) }
    }

    fn names(&self, card: &Card) -> [String; 2] {
        let f: &[Fighter] = fighters();
        card.slots().map(|w| w.map_or(t("You").to_owned(), |w| f[w].name.clone()))
    }

    /// `ours`: it was not the player who let it come to this.
    fn call_off(&mut self, text: &str, ours: bool) {
        self.log.push(format!("called off: {text}"));
        let text = t(text);
        if self.side {
            self.no_strangers(30.0);
            return;
        }
        let under_way = matches!(self.card, Some(Card::Gauntlet { .. })) && self.run.beaten > 0;
        let text = if self.career.open_bet > 0 {
            self.refund();
            self.announce("no_contest");
            tr!("{1} Your money goes back.", text)
        } else if under_way && self.run.cleared() > 0 {
            // The entry is spent by now, the pot of the cleared rounds is not.
            tr!("{1} Crane pays you the pot, ${2}.", text, self.pay_out())
        } else {
            self.announce("no_contest");
            if under_way && ours {
                let fee = fee(self.run.hard);
                self.career.earned += fee;
                self.owe(fee);
                tr!("{1} Your money goes back.", text)
            } else if under_way {
                tr!("{1} The run is over.", text)
            } else {
                text.to_owned()
            }
        };
        self.step_away(&text, false);
        self.note(text, 5.0);
    }

    fn intro(&mut self, t: f32, spoke: bool) {
        self.mode = Mode::Intro { t, spoke };
        let Some(card) = self.card.clone() else {
            self.show(Page::Main);
            return;
        };
        if !spoke && t > 0.6 {
            self.mode = Mode::Intro { t, spoke: true };
            if self.set.camera && card.with_player() && !matches!(card, Card::Gauntlet { .. }) {
                self.stage.opening(&mut self.game, Side::B);
            }
            if let Some(who) = card.slots()[1] {
                let r = self.career.rival(&fighters()[who].id);
                // They remember.
                let cue = match card {
                    Card::Opener { .. } => Cue::Entrance,
                    _ if r.beat_player + r.lost_to_player == 0 => Cue::Entrance,
                    _ if r.lost_to_player >= r.beat_player => Cue::RivalLost,
                    _ => Cue::RivalWon,
                };
                self.speaks(who, cue);
            }
        }
        let seen = if self.set.camera && card.with_player() && !matches!(card, Card::Gauntlet { .. }) { OPENING + 0.7 } else { 2.5 };
        if t < seen || t < 9.0 && self.talk.busy() {
            return;
        }
        self.stage.end_opening(&mut self.game);
        if card.with_player() {
            self.ready(0.0, 0.001);
        } else {
            self.first_bell();
        }
    }

    fn first_bell(&mut self) {
        let Some(card) = self.card.clone() else {
            self.show(Page::Main);
            return;
        };
        let seed = self.rng.word();
        if let Card::Four { who, .. } = &card {
            let tier = self.career.tier;
            let styles = who.map(|w| in_form(trained(w, tier, self.career.rival(&fighters()[w].id).lost_to_player), &self.career.form(&fighters()[w].id)));
            self.fray = Some(Fray::new(PLAYER_HP * self.career.fitness(&self.me()), styles, self.set.hurt.clamp(0.3, 2.0), seed));
            self.log.push(format!("four seed {seed}, tier {tier}, {:?}", who.map(|w| fighters()[w].name.as_str())));
            (self.mode, self.mood, self.status, self.came_back_said) = (Mode::Four, Mood::default(), 0.0, false);
            self.fx(Fx::Bell, 0.9);
            self.banner(t("Everyone for themselves"), "", 1.8);
            self.announce("fight");
            return;
        }
        let tier = match &card {
            Card::Main { .. } => self.career.tier,
            Card::Gauntlet { .. } => self.run.tier(),
            Card::Opener { .. } | Card::Four { .. } => 2,
        };
        let style = |w: usize, c: &Career| in_form(trained(w, tier, if card.with_player() { c.rival(&fighters()[w].id).lost_to_player } else { 0 }), &c.form(&fighters()[w].id));
        let mut rules = Rules { hurt: if card.with_player() { self.set.hurt.clamp(0.3, 2.0) } else { 1.0 }, ..Rules::default() };
        if matches!(card, Card::Gauntlet { .. }) {
            rules.rounds = 1;
            rules.round_len = 180.0;
        }
        let [a, b] = card.slots();
        let Some(b) = b else { return };
        let mut foe = style(b, &self.career);
        if matches!(card, Card::Main { .. }) && self.career.is_gate(&fighters()[b].id) {
            // Whoever holds a door has earned it.
            (foe.hp, foe.power) = (foe.hp * 1.1, foe.power * 1.05);
        }
        if matches!(card, Card::Gauntlet { .. }) {
            let (round, k) = self.run.spot();
            let (hp, power) = survivor(round, k, self.run.hard);
            (foe.hp, foe.power) = (hp, foe.power * power);
        }
        let a = match a {
            Some(w) => Err(style(w, &self.career)),
            None => Ok(if matches!(card, Card::Gauntlet { .. }) { self.run.hp } else { PLAYER_HP * self.career.fitness(&self.me()) }),
        };
        let mut bout = Bout::new(a, foe, rules, seed);
        // Somebody who was beaten up lately does not start fresh.
        if !matches!(card, Card::Gauntlet { .. }) {
            for (c, w) in bout.c.iter_mut().zip(card.slots()) {
                c.hp *= 1.0 - w.map_or(0.0, |w| self.career.form(&fighters()[w].id).hurt);
            }
        }
        self.bout = Some(bout);
        self.covers = 0;
        self.log.push(format!("bout seed {seed}, tier {tier}, {:?}", self.names(&card)));
        self.mode = Mode::Fight;
        // Never on the first nights, never twice in a row, and only where a street leads to the cage.
        self.raid = (self.set.raids && matches!(card, Card::Main { .. }) && self.venue.is_some() && self.career.nights > 3 && self.career.calm_nights >= QUIET && self.rng.chance(RAID))
            .then(|| 20.0 + 60.0 * self.rng.unit());
        self.mood = Mood::default();
        self.status = 0.0;
        self.came_back_said = false;
    }

    // --- the bout ---

    fn fight(&mut self, dt: f32, input: &Input) {
        let (Some(mut bout), Some(card)) = (self.bout.take(), self.card.clone()) else {
            self.call_off("The bout is off.", true);
            return;
        };
        self.stage.live = bout.phase == Phase::Fight && bout.over().is_none();
        // Who needs a breather may stay away for a while.
        self.stage.patience = [0, 1].map(|i| match bout.c[i].plan {
            Plan::Cover => 3.5,
            Plan::Box => 1.3,
            Plan::Press | Plan::AllIn => 0.7,
        });
        let rest = self.bout.as_ref().is_some_and(Bout::fists_rest);
        self.stage.fists_rest(&mut self.game, rest, dt);
        let mut look = self.stage.look(&mut self.game, dt);
        look.mash = input.presses.iter().filter(|p| **p == Press::Use).count() as u32;
        self.look = look;
        let known = [self.career.moves.clone(), self.career.player_moves.clone()];
        if let Some((mine, action)) = self.stage.learn(&mut self.game, &look, &known) {
            let list = if mine { &mut self.career.player_moves } else { &mut self.career.moves };
            if !list.contains(&action) && list.len() < 24 {
                list.push(action);
                self.dirty = true;
                self.log.push(format!("learned a swing of {}: {action:08X}", if mine { "the player" } else { "a fighter" }));
            }
        }
        let events = bout.tick(dt, &look);
        let left = [0, 1].map(|i| bout.c[i].hp / bout.c[i].max);
        self.mood.tick(dt, (bout.phase == Phase::Fight).then_some(left));
        self.bout = Some(bout);
        if self.heard() {
            let n = self.mood.filming(self.stage.watching());
            self.stage.phones_up(&mut self.game, n);
        }
        for e in events {
            self.happened(e, &card);
        }
        self.hoarse -= dt;
        if self.mood.bored() && self.heard() {
            self.stage.bored(&mut self.game);
            self.shout("dull");
        }
        let on = self.bout.as_ref().is_some_and(|b| b.phase == Phase::Fight && b.over().is_none());
        if let Some(left) = self.raid.as_mut().filter(|_| on) {
            *left -= dt;
            if *left <= 0.0 {
                self.police();
                return;
            }
        }
        self.status -= dt;
        if self.status <= 0.0 && let Some(b) = self.bout.as_ref() {
            self.status = 5.0;
            self.log.push(format!(
                "t {:.0} {:?} round {} clock {:.0} dist {:.1} | A hp {:.0} tank {:.0} swings {} landed {} | B hp {:.0} tank {:.0} swings {} landed {} orders {} unheard {} ways {:?}",
                b.age, b.phase, b.round, b.clock, look.dist, b.c[0].hp, b.c[0].tank, b.c[0].thrown, b.c[0].landed, b.c[1].hp, b.c[1].tank, b.c[1].thrown,
                b.c[1].landed, b.c[1].ordered, b.c[1].refused, self.stage.ways
            ));
        }
    }

    fn happened(&mut self, e: Event, card: &Card) {
        let slots = card.slots();
        let who = |s: Side| slots[s.i()];
        let names = self.names(card);
        let name = |s: Side| names[s.i()].clone();
        match e {
            Event::Bell(n) => {
                self.fx(Fx::Bell, 0.9);
                let rounds = self.bout.as_ref().map_or(3, |b| b.rules.rounds);
                self.banner(tr!("Round {1}", n), "", 1.8);
                self.announce(if n == 1 { "fight" } else if n == rounds { "last_round" } else { "round" });
            }
            Event::RoundOver(n) => {
                self.fx(Fx::Bell, 0.9);
                self.announce("round_over");
                self.log.push(format!("round {n} over"));
            }
            Event::Engage(s) => self.stage.engage(&mut self.game, s),
            Event::Apart(s) => {
                self.stage.part(&mut self.game, s);
                self.announce("fight");
                self.log.push(format!("{s:?} hangs on to the other one: parted"));
            }
            Event::Turn(s, long, hit) => self.log.push(format!("{s:?} {} after {long:.1} s", if hit { "hit back" } else { "did not hit back" })),
            Event::Covers(s, long) => {
                self.stage.covers(s);
                self.covers += 1;
                // Said the first time in a fight.
                if self.covers == 1 && let Some(who) = self.last_foe {
                    self.note(tr!("{1} covers up. Wait for your opening.", fighters()[who].name), 2.5);
                }
                self.log.push(format!("{s:?} covers up for {long:.1} s"));
            }
            Event::Stagger(s, seconds) => self.stage.stagger(s, seconds),
            Event::Strike(s, _) => {
                let mut moves = self.career.moves.clone();
                if moves.is_empty() {
                    moves.clone_from(&self.career.player_moves);
                }
                let idle = self.bout.as_ref().is_some_and(|b| b.age > 10.0 && b.c[s.i()].thrown == 0 || b.c[s.i()].refused >= 2);
                if self.career.moves.is_empty() && idle {
                    // Before a fighter counts as unwilling. What works is kept.
                    if let Some(action) = self.stage.try_unknown(&mut self.game, s) {
                        self.log.push(format!("the game took the untried action {action:08X}"));
                        self.career.moves.push(action);
                        self.dirty = true;
                        return;
                    }
                }
                if moves.is_empty() {
                    // A fighter was seen doing this one in the game.
                    moves.push(SEEN_SWING);
                }
                self.stage.strike(&mut self.game, s, &moves);
            }
            Event::Return(s, at_once) => {
                self.log.push(format!("{} left the ring, back {}", name(s), if at_once { "at once" } else { "on foot" }));
                self.stage.send_back(&mut self.game, s, at_once);
            }
            Event::Corner(s) => self.stage.to_corner(&mut self.game, s),
            Event::Swing(s) => {
                if let Some(w) = who(s)
                    && self.rng.chance(0.7)
                {
                    self.speaks(w, Cue::Swing);
                }
            }
            Event::Missed(_) | Event::Guard(_) => {}
            Event::Plan(s, plan) => self.log.push(format!("{}: {plan:?}", name(s))),
            Event::Hit { on, weight, took, blocked, by_game } => self.hit(on, weight, took, blocked, by_game, card),
            Event::Tired(s) => {
                if let Some(w) = who(s) {
                    self.speaks(w, Cue::Tired);
                }
            }
            Event::LastStand(s) => {
                self.log.push(format!("last stand of {}", name(s)));
            }
            Event::Down(s, n) => {
                self.log.push(format!("{} goes down, number {n}", name(s)));
                let stop = self.talk.cut();
                self.say(stop);
                self.stage.floor(&mut self.game, s);
                self.mood.down();
                self.sound.mix(|m| m.stir(0.9));
                self.stage.cheer(&mut self.game, true);
                if !self.side {
                    self.game.shake(0.5);
                }
                // The one that ends it gets a last look.
                let last = self.bout.as_ref().is_some_and(|b| b.over().is_some() || n >= b.rules.max_downs);
                if last && card.with_player() {
                    self.stage.last_look(&mut self.game, s);
                }
                self.announce("down");
            }
            Event::Count(s, n) => {
                self.hud.count = Some((name(s), n, None));
            }
            Event::Up(s) => {
                self.log.push(format!("{} is up again", name(s)));
                self.stage.rise(&mut self.game, s);
                match who(s) {
                    Some(w) if self.rng.chance(0.65) => self.speaks(w, Cue::Up),
                    _ => self.announce("up"),
                }
            }
            Event::Foul(_, n) => {
                self.log.push(format!("foul {n}"));
                self.announce(["warning", "point_off", "disqualified"][n.clamp(1, 3) as usize - 1]);
                self.note([t("Not on the floor. Warning."), t("Not on the floor. Points off."), t("Disqualified.")][n.clamp(1, 3) as usize - 1], 3.0);
            }
            Event::ComeBack(n) => {
                if !self.came_back_said {
                    self.came_back_said = true;
                    self.announce("come_back");
                }
                self.note(tr!("Back into the cage!  {1}", n), 1.2);
            }
            Event::Over(end) => {
                self.last_end = Some(end);
                self.sum_up();
                self.settle(end);
            }
        }
    }

    fn hit(&mut self, on: Side, weight: Weight, took: f32, blocked: bool, by_game: bool, card: &Card) {
        let hard = weight == Weight::Heavy;
        let left = self.bout.as_ref().map_or(1.0, |b| b.c[on.i()].hp / b.c[on.i()].max);
        if !self.side {
            self.log.push(format!("hit on {on:?} {weight:?} {took:.1}{}{}", if blocked { " blocked" } else { "" }, if by_game { " by the game" } else { "" }));
        }
        if card.with_player() {
            if on == Side::B && hard && left > 0.0 {
                self.stage.jolt(&mut self.game);
            }
            if on == Side::A && !blocked {
                self.hud.red = if hard { 1.0 } else { 0.6 };
            }
            if !by_game {
                self.stage.feel(&mut self.game, on, hard);
            }
        }
        // The crowd wakes up when somebody takes a real beating, not at every punch.
        if !blocked {
            self.mood.blow(took, hard);
            let b = &mut self.beating[on.i()];
            b.push_back((self.time, took));
            while b.front().is_some_and(|x| self.time - x.0 > 5.0) {
                b.pop_front();
            }
            if hard && b.iter().map(|x| x.1).sum::<f32>() >= BEATING && self.time - self.cheered > 14.0 {
                self.cheered = self.time;
                b.clear();
                self.sound.mix(|m| m.stir(0.5));
                self.stage.cheer(&mut self.game, false);
            }
        }
        if hard {
            if card.slots()[on.i()].is_some() {
                let stop = self.talk.cut();
                self.say(stop);
            }
        }
        if left <= 0.0 {
            return;
        }
        let victim = card.slots()[on.i()];
        if card.with_player() && on == Side::A && left < 0.3 && self.rng.chance(0.3) {
            self.shout("worried");
        } else if hard && !blocked && self.rng.chance(0.2) {
            self.shout("wow");
        }
        if hard && self.rng.chance(0.3) {
            self.announce("big_hit");
        } else if left < 0.25 && self.rng.chance(0.25) && let Some(w) = victim {
            self.announce(if fighters()[w].female { "hurt_f" } else { "hurt_m" });
        } else if let Some(w) = victim
            && self.rng.chance(0.8)
        {
            self.speaks(w, if left < 0.45 { Cue::HurtLow } else { Cue::Hurt });
        } else if let Some(w) = card.slots()[on.other().i()]
            && self.rng.chance(0.3)
        {
            self.speaks(w, Cue::Swing);
        } else if self.rng.chance(0.04) {
            self.announce("talking");
        }
    }

    // --- four in the cage ---

    /// What each of them puts in.
    pub(crate) fn each(&self) -> i64 {
        // With less in the wallet they play for less.
        let most = self.career.tier.min(4) as usize;
        EACH[..=most].iter().rev().copied().find(|e| self.cash.is_none_or(|c| c >= *e)).unwrap_or(EACH[0])
    }

    fn rows(&self) -> Vec<Row> {
        let mut all = vec![Row::Night, Row::Survival(false), Row::Survival(true), Row::Bet, Row::Card, Row::Four, Row::Records];
        if self.career.injury(&self.me()) > 0 {
            all.push(Row::Doctor);
        }
        all.push(Row::Leave);
        all
    }

    fn four(&mut self, dt: f32) {
        let (Some(mut f), Some(card)) = (self.fray.take(), self.card.clone()) else {
            self.call_off("The bout is off.", true);
            return;
        };
        self.stage.live = !f.over;
        let look = self.stage.look_at_four(&mut self.game, dt, f.m.map(|m| m.foe), f.m.map(|m| m.out));
        let news = f.tick(dt, &look);
        let near = f.m.iter().filter(|m| !m.out).map(|m| m.hp / m.max).fold(1.0, f32::min);
        self.mood.tick(dt, Some([near, near]));
        self.fray = Some(f);
        let n = self.mood.filming(self.stage.watching());
        self.stage.phones_up(&mut self.game, n);
        self.hoarse -= dt;
        if self.mood.bored() {
            self.stage.bored(&mut self.game);
            self.shout("dull");
        }
        for e in news {
            self.four_news(e, &card);
        }
        self.status -= dt;
        if self.status <= 0.0 && let Some(f) = self.fray.as_ref() {
            self.status = 5.0;
            let all: Vec<_> = f.m.iter().map(|m| format!("{:.0}{} after {:?} swings {} landed {}", m.hp, if m.out { " out" } else { "" }, m.foe, m.thrown, m.landed)).collect();
            self.log.push(format!("four {:.0} s: {all:?}, ways {:?}", f.age, self.stage.ways));
        }
    }

    fn four_news(&mut self, e: News, card: &Card) {
        let who = |i: usize| card.bodies().iter().find(|b| b.0 == i).map(|b| b.1);
        let name = |i: usize| who(i).map_or(t("You").to_owned(), |w| fighters()[w].name.clone());
        match e {
            News::Target(i, j) => self.stage.target(&mut self.game, i, j),
            News::Strike(i, j) => {
                let mut moves = self.career.moves.clone();
                if moves.is_empty() {
                    moves.clone_from(&self.career.player_moves);
                }
                if moves.is_empty() {
                    moves.push(SEEN_SWING);
                }
                self.stage.strike_at(&mut self.game, i, j, &moves);
            }
            News::Hit { on, by, took, hard, by_game } => {
                self.mood.blow(took, hard);
                if on == 0 {
                    self.hud.red = if hard { 1.0 } else { 0.6 };
                    if !by_game {
                        self.stage.hurt_by(&mut self.game, by, hard);
                    }
                } else if by == 0 && hard {
                    self.stage.jolt(&mut self.game);
                }
                let left = self.fray.as_ref().map_or(1.0, |f| f.m[on].hp / f.m[on].max);
                if on == 0 && left < 0.3 && self.rng.chance(0.25) {
                    self.shout("worried");
                } else if hard && self.rng.chance(0.2) {
                    self.shout("wow");
                } else if let Some(w) = who(on).filter(|_| by == 0 && left > 0.0)
                    && self.rng.chance(0.5)
                {
                    self.speaks(w, if left < 0.45 { Cue::HurtLow } else { Cue::Hurt });
                }
            }
            News::Out(i, by) => {
                self.log.push(format!("{} is out, by {}", name(i), if i == by { "nobody".into() } else { name(by) }));
                self.stage.fell(&mut self.game, i);
                self.mood.down();
                self.sound.mix(|m| m.stir(0.8));
                self.stage.cheer(&mut self.game, true);
                let left = self.fray.as_ref().map_or(0, Fray::standing);
                if i > 0 && left > 1 {
                    self.note(tr!("{1} is out. {2} left.", name(i), left), 2.5);
                }
                self.announce("down");
            }
            News::Return(i, at_once) => self.stage.back_in(&mut self.game, i, at_once),
            News::ComeBack(n) => {
                if !std::mem::replace(&mut self.came_back_said, true) {
                    self.announce("come_back");
                }
                self.note(tr!("Back into the cage!  {1}", n), 1.2);
            }
            News::LastTwo => {
                self.fx(Fx::Bell, 0.7);
                self.banner(t("The last two"), "", 2.0);
            }
            News::Won(w) => self.settle_four(Some(w), card),
            News::Off(why) => {
                self.log.push(format!("four called off: {why}"));
                self.settle_four(None, card);
            }
        }
    }

    fn settle_four(&mut self, winner: Option<usize>, card: &Card) {
        let Card::Four { who, each } = card else { return };
        let (pot, mine) = (each * MEN as i64, winner == Some(0));
        self.fx(Fx::Bell, 1.0);
        self.sound.mix(|m| m.stir(1.0));
        if let Some(loser) = self.fray.as_ref().and_then(|f| if mine { (1..MEN).rev().find(|i| f.m[*i].out) } else { None }) {
            self.stage.last_look_at(&mut self.game, loser);
        }
        self.stage.four_done(&mut self.game, winner);
        let (left, beaten) = self.fray.as_ref().map_or((1.0, 0), |f| (f.m[0].hp / f.m[0].max, f.m[0].beat));
        let (title, small) = match winner {
            None => {
                self.refund();
                self.announce("no_contest");
                (t("No contest").to_owned(), t("Your money goes back.").to_owned())
            }
            Some(w) => {
                self.career.open_bet = 0;
                let sum = if mine { pot } else { 0 };
                self.career.earned += sum - each;
                self.owe(sum);
                self.tonight += (sum - each).max(0);
                self.career.fours += 1;
                self.career.fours_won += mine as u32;
                self.count_tonight(Some(mine));
                self.career.season_bout(Some(mine), sum - each);
                self.career.sore = self.career.sore.max((1.0 - left.clamp(0.0, 1.0)) * 0.12).min(career::SORE);
                self.announce("over");
                if mine {
                    self.speaks(who[2], Cue::Lose);
                    self.announce("paid");
                    (t("You win").to_owned(), tr!("The pot is yours: ${1}", sum))
                } else {
                    if left <= 0.0 {
                        let me = self.me();
                        let n = self.career.injure(&me);
                        self.limp_check = 0.0;
                        self.log.push(format!("hurt, step {n}, body {me}"));
                        self.note(t("You are hurt. Sleep it off, or see the doctor at the cage."), 6.0);
                    }
                    self.speaks(who[w.clamp(1, 3) - 1], Cue::Win);
                    self.announce("lose");
                    (t("You lose").to_owned(), tr!("{1} takes the pot", fighters()[who[w.clamp(1, 3) - 1]].name))
                }
            }
        };
        let won = winner.map_or("nobody".to_owned(), |w| if w == 0 { "the player".into() } else { fighters()[who[w.clamp(1, 3) - 1]].name.clone() });
        self.log.push(format!("four settled: {won} wins, each {each}, paid to the player {}, {beaten} beaten by the player", if mine { pot } else { 0 }));
        self.last_end = None;
        self.stage.cheer(&mut self.game, true);
        self.banner(title, small, 6.0);
        self.mode = Mode::After { t: 6.5, next: None };
        self.save();
    }

    /// The whole bout in a few lines, enough to answer questions afterwards.
    fn sum_up(&mut self) {
        let (Some(b), Some(card)) = (self.bout.as_ref(), self.card.as_ref()) else { return };
        let names = self.names(card);
        let mut lines = vec![format!("bout over after {:.0} s in round {}: {:?}", b.age, b.round, b.over())];
        for (s, name) in [Side::A, Side::B].into_iter().zip(names) {
            let c = &b.c[s.i()];
            lines.push(format!(
                "  {name}: hp {:.0}/{:.0}, points {:.0}, swings {}, landed {}, downs {}, fouls {}, orders {}, unheard {}",
                c.hp, c.max, b.points(s), c.thrown, c.landed, c.downs, c.fouls, c.ordered, c.refused
            ));
        }
        self.log.extend(lines);
    }

    fn settle(&mut self, end: End) {
        let Some(card) = self.card.clone() else { return };
        self.hud.count = None;
        // Did not throw a single punch: maybe this body cannot, so it is not picked again and again.
        if matches!(end, End::Win(Side::A, How::Disqualified)) && self.bout.as_ref().is_some_and(|b| b.c[1].thrown == 0) && let Some(w) = card.slots()[1] {
            self.career.rivals.entry(fighters()[w].id.clone()).or_default().refused += 1;
            self.career.lazy.push(self.looks[1]);
        }
        let winner = if let End::Win(s, _) = end { Some(s) } else { None };
        let how = match end {
            End::Win(_, How::Knockout | How::CountedOut) => t("Knockout"),
            End::Win(_, How::ThreeDowns) => t("Three knockdowns"),
            End::Win(_, How::Points) => t("On points"),
            End::Win(_, How::Disqualified) => t("Disqualified"),
            End::Win(_, How::LeftTheRing) => t("Out of the cage"),
            End::Draw => t("Draw"),
            End::NoContest(_) => t("No contest"),
        };
        let knockout = matches!(end, End::Win(_, How::Knockout | How::CountedOut | How::ThreeDowns));
        self.fx(Fx::Bell, 1.0);
        self.sound.mix(|m| m.stir(1.0));
        self.stage.aftermath(&mut self.game, winner);
        self.announce(match end {
            End::Win(..) => "over",
            End::Draw => "draw",
            End::NoContest(_) => "no_contest",
        });
        let names = self.names(&card);
        // Before anything is written down: the odds are those of the moment the bet was made.
        let odds = if let Card::Opener { a, b, on, .. } = &card { self.side_odds([*a, *b], *on) } else { 1.0 };
        if !matches!(end, End::NoContest(_)) && !matches!(card, Card::Gauntlet { .. }) {
            let left = self.bout.as_ref().map_or([0.5; 2], |b| [0, 1].map(|i| b.c[i].hp / b.c[i].max));
            self.career.boxed(card.slots().map(|w| w.map(|w| fighters()[w].id.as_str())), winner.map(Side::i), knockout, left);
        }
        let mut next = None;
        let mut all_done = false;
        let mut small = how.to_owned();
        if let End::NoContest(why) = end {
            self.log.push(format!("no contest: {why}"));
            self.refund();
            small = t("Your money goes back.").into();
            if let Card::Opener { stake: stake @ 1.., .. } = &card {
                self.result = Some(((None, t("Bet returned").into(), tr!("No contest. Your ${1} go back to you.", stake)), RESULT));
            }
            if matches!(card, Card::Gauntlet { .. }) && self.run.beaten > 0 {
                next = Some(if self.run.cleared() > 0 { Page::Next } else { Page::Go });
                small = t("Again.").into();
            }
        } else {
            match &card {
                Card::Main { who, stake, odds } => {
                    let id = fighters()[*who].id.clone();
                    let quick = winner == Some(Side::A) && knockout && self.bout.as_ref().is_some_and(|b| b.round == 1 && b.age < QUICK);
                    let bonus = if quick { self.prize() / 5 } else { 0 };
                    let purse = self.prize() + bonus;
                    let at_door = self.career.is_gate(&id) && !self.career.champion && self.career.tier < 4;
                    // Whoever wins the card can go on, three times at most.
                    let more = winner == Some(Side::A) && self.extra < AFTER_HOURS && (self.extra > 0 || self.night.is_some());
                    self.night = None;
                    self.extra = if more { self.extra } else { 0 };
                    let progress = self.career.main_event(&id, winner.map(|w| w == Side::A), knockout);
                    self.career.open_bet = 0;
                    let sum = match winner {
                        Some(Side::A) => purse + (*stake as f32 * odds) as i64,
                        Some(Side::B) => 0,
                        None => *stake,
                    };
                    self.career.earned += sum - stake;
                    self.owe(sum);
                    self.tonight += (sum - stake).max(0);
                    self.count_tonight(winner.map(|w| w == Side::A));
                    self.career.season_bout(winner.map(|w| w == Side::A), sum - stake);
                    self.career.calm_nights = self.career.calm_nights.saturating_add(1).min(99);
                    if winner == Some(Side::B) && knockout {
                        let me = self.me();
                        let n = self.career.injure(&me);
                        self.limp_check = 0.0;
                        self.log.push(format!("hurt, step {n}, body {me}"));
                    }
                    if more {
                        next = Some(Page::Late);
                    }
                    match winner {
                        Some(Side::A) => {
                            // The prize is there without a bet too.
                            small = if *stake > 0 { tr!("{1}   prize ${2}, bet pays ${3}", how, purse, sum - purse) } else { tr!("{1}   prize ${2}", how, purse) };
                            self.speaks(*who, Cue::Lose);
                            self.announce(if progress == Progress::Belt { "belt" } else { "paid" });
                        }
                        Some(Side::B) => {
                            if *stake > 0 {
                                small = format!("{how}   -${stake}");
                            }
                            self.speaks(*who, Cue::Win);
                            self.announce("lose");
                        }
                        None => {}
                    }
                    let extra = match progress {
                        Progress::Rung => tr!("{1} is behind you. New rung: {2}", fighters()[*who].name, t(TIERS[self.career.tier.min(4) as usize])),
                        Progress::Same if at_door && winner == Some(Side::B) => tr!("{1} keeps the door shut. Win once more, then try again.", fighters()[*who].name),
                        Progress::Belt => t("You are the champion.").into(),
                        Progress::Defended => tr!("Defence number {1}", self.career.defences),
                        Progress::LostBelt => t("The belt is gone.").into(),
                        Progress::Same if bonus > 0 => tr!("Quick work: ${1} of it is extra.", bonus),
                        Progress::Same if winner == Some(Side::B) && knockout => t("You are hurt. Sleep it off, or see the doctor at the cage.").into(),
                        Progress::Same => String::new(),
                    };
                    if !extra.is_empty() {
                        self.note(extra, 6.0);
                    }
                    self.log.push(format!("main event settled: {winner:?}, {sum} paid, {progress:?}"));
                }
                Card::Opener { a, b, on, stake } => {
                    self.career.open_bet = 0;
                    let sum = match winner {
                        Some(w) if w == *on => (*stake as f32 * odds) as i64,
                        Some(_) => 0,
                        None => *stake,
                    };
                    self.career.earned += sum - stake;
                    self.owe(sum);
                    self.tonight += (sum - stake).max(0);
                    if let Some(w) = winner {
                        self.speaks(if w == Side::A { *a } else { *b }, Cue::Win);
                    }
                    if *stake > 0 {
                        let mine = &names[on.i()];
                        self.result = Some((match winner {
                            Some(w) if w == *on => (Some(true), tr!("Bet won   +${1}", sum - stake), tr!("{1} wins. Crane pays you ${2}.", mine, sum)),
                            Some(w) => (Some(false), tr!("Bet lost   -${1}", stake), tr!("{1} wins. Your money was on {2}.", names[w.i()], mine)),
                            None => (None, t("Bet returned").into(), tr!("A draw. Your ${1} go back to you.", stake)),
                        }, RESULT));
                    }
                    self.log.push(format!("opener settled: {winner:?}, bet {stake} on {on:?}, {sum} paid"));
                }
                // Settled by itself, never here.
                Card::Four { .. } => {}
                Card::Gauntlet { who, .. } => {
                    // The entry is spent, but not on a draw at the very start: should the next one be called off, it goes back.
                    if winner.is_some() || self.run.beaten > 0 {
                        self.career.earned -= std::mem::take(&mut self.career.open_bet);
                    }
                    if winner == Some(Side::B) {
                        self.speaks(*who, Cue::Win);
                        self.log.push(format!("{} lost after {}", self.run.name(), self.run.beaten));
                        small = tr!("{1}   the pot is gone", how);
                        self.run = Run::default();
                    } else if winner.is_none() {
                        // Nobody was beaten: the same place in the round again, against somebody else, as hurt as before.
                        self.run.hp = self.bout.as_ref().map_or(self.run.hp, |b| b.c[0].hp).clamp(10.0, PLAYER_HP);
                        self.log.push(format!("{}: a draw, still {} beaten", self.run.name(), self.run.beaten));
                        small = t("Nobody wins. Once more.").into();
                        next = Some(Page::Go);
                    } else {
                        self.speaks(*who, Cue::Lose);
                        self.run.beaten += 1;
                        let round_done = self.run.beaten.is_multiple_of(PER_ROUND);
                        // A quarter back after every round.
                        let back = if round_done { PLAYER_HP / 4.0 } else { 0.0 };
                        self.run.hp = (self.bout.as_ref().map_or(1.0, |b| b.c[0].hp) + back).clamp(10.0, PLAYER_HP);
                        let best = if self.run.hard { &mut self.career.hardcore_best } else { &mut self.career.survival_best };
                        *best = (*best).max(self.run.beaten / PER_ROUND);
                        next = Some(if round_done { Page::Next } else { Page::Go });
                        if !self.run.hard && self.run.cleared() >= SURVIVAL_ROUNDS {
                            let sum = self.pay_out();
                            all_done = true;
                            small = tr!("${1}. Take it and run.", sum);
                            next = Some(Page::Main);
                        }
                    }
                }
            }
        }
        if let (Card::Opener { .. }, Some(n), false) = (&card, self.night.as_mut(), self.side) {
            n.left = n.left.saturating_sub(1);
            next = Some(Page::Card);
        }
        let title = match winner {
            _ if all_done => t("Survival complete").to_owned(),
            Some(Side::A) if card.with_player() => t("You win").to_owned(),
            Some(Side::B) if card.with_player() => t("You lose").to_owned(),
            Some(w) => tr!("{1} wins", names[w.i()]),
            None => how.to_owned(),
        };
        self.stage.cheer(&mut self.game, true);
        self.banner(title, small, 6.0);
        self.mode = Mode::After { t: 6.5, next };
        self.save();
    }

    /// What the screen shows, and which keys are wanted.
    fn draw(&mut self) {
        if !self.stage.up() || self.mode == Mode::Open {
            return;
        }
        let shown = self.card.as_ref().zip(self.fray.as_ref()).filter(|_| matches!(self.mode, Mode::Four | Mode::After { .. }));
        self.hud.four = shown.map_or(Vec::new(), |(card, f)| {
            let mut names = vec![t("You").to_owned()];
            names.extend(card.bodies().iter().map(|b| fighters()[b.1].name.clone()));
            names.into_iter().zip(&f.m).map(|(name, m)| FourView { name, hp: (m.hp / m.max).clamp(0.0, 1.0), out: m.out, after_you: m.foe == Some(0) && !m.out }).collect()
        });
        if self.side && self.away > RINGSIDE {
            (self.hud.fight, self.hud.count) = (None, None);
            return;
        }
        if !self.side {
            self.hud.prompt = None;
        }
        if !matches!(self.mode, Mode::Menu(_)) && self.ringside.is_none() {
            self.hud.menu = None;
        }
        // Once it is over the run may already be paid out and empty: the line stays as it was.
        let shown = self.hud.fight.take().map(|f| f.round).filter(|_| matches!(self.mode, Mode::After { .. }));
        self.hud.fight = match (&self.bout, &self.card, &self.mode) {
            (Some(b), Some(card), Mode::Fight | Mode::After { .. }) => Some(FightView {
                names: self.names(card),
                hp: [0, 1].map(|i| (b.c[i].hp / b.c[i].max).clamp(0.0, 1.0)),
                tank: [0, 1].map(|i| (b.c[i].tank / 100.0).clamp(0.0, 1.0)),
                downs: [b.c[0].downs, b.c[1].downs],
                round: if b.rules.rounds == 1 { shown.unwrap_or_else(|| self.run_label()) } else { tr!("Round {1} of {2}", b.round, b.rules.rounds) },
                clock: if let Phase::Break(t) = b.phase { t } else { b.clock.max(0.0) },
                player: card.with_player(),
                plan: [0, 1].map(|i| match b.c[i].plan {
                    Plan::Cover => Some(t("covers up")),
                    Plan::Press => Some(t("pushes")),
                    Plan::AllIn => Some(t("all in")),
                    Plan::Box => None,
                }).map(|p| p.filter(|_| b.phase == Phase::Fight)),
            }),
            _ => None,
        };
        let mut wants = Wants::Nothing;
        match self.bout.as_ref().map(|b| (b.phase, b.c[0].style.is_none())) {
            Some((Phase::Count { down, will, .. }, player)) if self.mode == Mode::Fight => {
                if down == Side::A && player {
                    wants = Wants::Use;
                    let n = self.hud.count.as_ref().map_or(0, |c| c.1);
                    self.hud.count = Some((t("You").into(), n, Some(will)));
                }
            }
            _ => self.hud.count = None,
        }
        if matches!(self.mode, Mode::Menu(_)) {
            wants = Wants::Menu;
        }
        // Between strangers the only key is the one for Crane, and that is asked for where the prompt is made.
        if !self.side {
            if self.crane_near && self.running() {
                wants = Wants::Both;
                self.hud.prompt = Some((self.on_offer(), t("Skip fight").into()));
            }
            self.hud.wants = wants;
        }
    }
}

#[cfg(feature = "auto")]
#[path = "auto.rs"]
mod auto;
