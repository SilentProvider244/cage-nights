//! Light without a lamp. The game keeps such a light for one picture only, and a mod is not called for every picture: about
//! one in a hundred and twenty went by without us, and the cage was dark in it. So the lights are only laid down by the
//! evening, and drawn by whichever script of the game comes first in a picture.
use crate::commands;
use pengvin_mod::Host;
use pengvin_mod::hooks::Natives;
use std::panic::catch_unwind;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// The cells of one light, as the game takes them.
pub type Light = [u64; 7];

/// Nobody laid any down for so long: the evening is over, or the game stands still.
const STALE: Duration = Duration::from_millis(400);

static NATIVES: OnceLock<Natives> = OnceLock::new();
static LAID: Mutex<(Vec<Light>, Option<Instant>)> = Mutex::new((Vec::new(), None));
static WATCHES: AtomicBool = AtomicBool::new(false);
static FRAME: AtomicU32 = AtomicU32::new(0);
/// Pictures with our light in them, and pictures in between that had none.
static DRAWN: AtomicU32 = AtomicU32::new(0);
static MISSED: AtomicU32 = AtomicU32::new(0);

/// Asks to be called with the first script of every picture. Without that the evening draws for itself.
pub fn watch(host: &Host) -> bool {
    let natives = host.natives();
    if !natives.exists(commands::DRAW_LIGHT_WITH_RANGE.hash) {
        return false;
    }
    let _ = NATIVES.set(natives);
    // SAFETY: a plain function of this library, without user data. PengVIn drops it with the mod.
    let on = unsafe { host.memory_ext().register_script_observer(every_picture, 0) }.is_some();
    WATCHES.store(on, Ordering::Relaxed);
    on
}

/// Takes the lights for the next pictures. False: they have to be drawn here and now.
pub fn lay(lights: &[Light]) -> bool {
    if !WATCHES.load(Ordering::Relaxed) {
        return false;
    }
    let mut laid = LAID.lock().unwrap_or_else(|e| e.into_inner());
    laid.0.clear();
    laid.0.extend_from_slice(lights);
    laid.1 = Some(Instant::now());
    true
}

/// How many pictures had our light and how many had not, since the last time this was asked.
pub fn count() -> (u32, u32) {
    (DRAWN.swap(0, Ordering::Relaxed), MISSED.swap(0, Ordering::Relaxed))
}

unsafe extern "C" fn every_picture(_user: usize, _thread: usize, frame: u32) -> bool {
    let _ = catch_unwind(|| {
        let before = FRAME.swap(frame, Ordering::Relaxed);
        if before == frame {
            return;
        }
        let lights = {
            let mut laid = LAID.lock().unwrap_or_else(|e| e.into_inner());
            if laid.1.is_none_or(|t| t.elapsed() > STALE) {
                *laid = (Vec::new(), None);
                return;
            }
            laid.0.clone()
        };
        let Some(natives) = NATIVES.get().filter(|_| !lights.is_empty()) else { return };
        for l in &lights {
            // SAFETY: on a script thread of the game, as the observer promises; the values were checked when they were laid down.
            let _ = unsafe { natives.invoke(commands::DRAW_LIGHT_WITH_RANGE.hash, l, &mut []) };
        }
        DRAWN.fetch_add(1, Ordering::Relaxed);
        MISSED.fetch_add(frame.wrapping_sub(before).saturating_sub(1).min(8), Ordering::Relaxed);
    });
    false
}

#[cfg(test)]
mod tests {
    #[test]
    fn without_an_observer_the_evening_draws_for_itself() {
        assert!(!super::lay(&[[0; 7]]));
        assert_eq!(super::count(), (0, 0));
    }
}
