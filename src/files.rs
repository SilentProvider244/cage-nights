//! Three plain text files in the mod's data folder for whoever wants fighters, people and places of their own. Written with
//! an explanation and no entries when they are missing. A line that makes no sense is left out and told in the log.
use crate::logic::ring::V3;
use crate::logic::roster::Fighter;
use std::collections::BTreeMap;
use std::path::Path;

const FIGHTERS: &str = "# Cage Nights: fighters of your own. One a line, read at the start of the game. They have no voice.
# name | m or f | style | one line about them | model (optional, 0x and 16 digits)
# style: brawler, flurry, heavy, counter or pressure
# Example, take the # away:
# Hank | m | heavy | never skips a meal
";
const CROWD: &str = "# Cage Nights: who comes to watch. One model a line, 0x and 16 digits. Empty: the people of the mod.
";
const PLACES: &str = "# Cage Nights: places of your own. One a line, read at the start of the game. Level ground, eight metres to every side.
# name | x | y | z of the ground | where the door looks, in degrees | people (4 to 40)
# Easier: bring the cage somewhere and press Keep this cage here in the settings.
";
const MOST: usize = 40;

#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    pub name: String,
    pub at: V3,
    pub door: f32,
    pub crowd: usize,
}

#[derive(Default)]
pub struct Own {
    pub fighters: Vec<Fighter>,
    pub crowd: Vec<u64>,
    pub places: Vec<Spot>,
    pub notes: Vec<String>,
}

/// Letters the overlay can draw and the game's text codes do not use.
fn words(s: &str, most: usize) -> String {
    s.chars().filter(|c| !c.is_control() && *c != '~').take(most).collect::<String>().trim().to_owned()
}

fn model(s: &str) -> Option<u64> {
    let s = s.trim().strip_prefix("0x").or_else(|| s.trim().strip_prefix("0X"))?;
    u64::from_str_radix(&s.replace('_', ""), 16).ok().filter(|m| *m != 0)
}

pub fn fighter(line: &str, n: usize) -> Option<Fighter> {
    let p: Vec<&str> = line.split('|').map(str::trim).collect();
    let (&[name, sex, style, tag], rest) = p.split_first_chunk::<4>()?;
    let name = words(name, 16);
    let female = match sex.to_lowercase().as_str() {
        "m" => false,
        "f" => true,
        _ => return None,
    };
    let style = style.to_lowercase();
    let body = match rest {
        [] | [""] => None,
        [m] => Some(model(m)?),
        _ => return None,
    };
    if name.is_empty() || !["brawler", "flurry", "heavy", "counter", "pressure"].contains(&style.as_str()) {
        return None;
    }
    Some(Fighter { id: format!("guest_{n}_{}", name.to_lowercase()), name, female, rung: 2, kind: style, tag: words(tag, 60), guest: true, body, lines: BTreeMap::new() })
}

pub fn spot(line: &str) -> Option<Spot> {
    let p: Vec<&str> = line.split('|').map(str::trim).collect();
    let &[name, x, y, z, door, crowd] = p.as_slice() else { return None };
    let num = |s: &str| s.parse::<f32>().ok().filter(|v| v.is_finite() && v.abs() < 20_000.0);
    let name = words(name, 24);
    let s = Spot { name, at: [num(x)?, num(y)?, num(z)?], door: num(door)?.to_radians(), crowd: crowd.parse().ok()? };
    (!s.name.is_empty() && (4..=40).contains(&s.crowd)).then_some(s)
}

fn lines(dir: &Path, file: &str, empty: &str, notes: &mut Vec<String>) -> Vec<String> {
    let path = dir.join(file);
    match std::fs::read(&path) {
        Ok(raw) if raw.len() > 1 << 18 => {
            notes.push(format!("{file}: too large, not read"));
            Vec::new()
        }
        Ok(raw) => String::from_utf8_lossy(&raw).trim_start_matches('\u{feff}').lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(str::to_owned).collect(),
        Err(e) => {
            if e.kind() == std::io::ErrorKind::NotFound {
                let _ = std::fs::create_dir_all(dir).and_then(|()| std::fs::write(&path, empty));
            }
            Vec::new()
        }
    }
}

/// Reads all three. Nothing in here can fail the start.
pub fn read(dir: &Path) -> Own {
    let mut own = Own::default();
    let mut notes = Vec::new();
    let mut take = |file: &str, empty: &str, add: &mut dyn FnMut(&str, usize) -> bool| {
        let all = lines(dir, file, empty, &mut notes);
        let (mut good, mut bad) = (0, Vec::new());
        for l in &all {
            if good < MOST && add(l, good + 1) { good += 1 } else { bad.push(words(l, 60)) }
        }
        if !all.is_empty() {
            notes.push(format!("{file}: {good} taken"));
        }
        if !bad.is_empty() {
            notes.push(format!("{file}: not understood or too many: {bad:?}"));
        }
    };
    take("fighters.txt", FIGHTERS, &mut |l, n| fighter(l, n).map(|f| own.fighters.push(f)).is_some());
    take("crowd.txt", CROWD, &mut |l, _| model(l).map(|m| own.crowd.push(m)).is_some());
    take("places.txt", PLACES, &mut |l, _| spot(l).filter(|s| own.places.iter().all(|p| crate::logic::ring::flat(p.at, s.at) > 60.0)).map(|s| own.places.push(s)).is_some());
    own.notes = notes;
    own
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn good_lines_are_taken_and_the_rest_is_told() {
        let dir = std::env::temp_dir().join(format!("cage2-{}-files", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // The first start writes the explanations, which are no entries.
        let own = read(&dir);
        assert!(own.fighters.is_empty() && own.crowd.is_empty() && own.places.is_empty() && own.notes.is_empty());
        let own = read(&dir);
        assert!(own.notes.is_empty() && dir.join("places.txt").exists(), "{:?}", own.notes);
        std::fs::write(dir.join("fighters.txt"), "\u{feff}# hello\r\nHank | M | Heavy | never skips a meal\r\nIda|f|counter|x|0x5C11_2C5E_731C_43FB\nNobody | x | heavy | y\nOne | m\nBad | m | heavy | z | 12\n~ | m | heavy | q").unwrap();
        std::fs::write(dir.join("crowd.txt"), "0xB2E0D4CE7C575834\nhello\n0x0").unwrap();
        std::fs::write(dir.join("places.txt"), "The Pit | 10 | -20.5 | 3 | 90 | 20\nToo near | 12 | -20 | 3 | 0 | 20\nNo | nan | 0 | 0 | 0 | 20\nMany | 500 | 0 | 0 | 0 | 900").unwrap();
        let own = read(&dir);
        assert_eq!(own.fighters.iter().map(|f| (f.name.as_str(), f.female, f.body)).collect::<Vec<_>>(), [("Hank", false, None), ("Ida", true, Some(0x5C11_2C5E_731C_43FB))]);
        assert_eq!((own.crowd.len(), own.places.len()), (1, 1));
        assert!((own.places[0].door - 1.5708).abs() < 0.001 && own.places[0].at == [10.0, -20.5, 3.0]);
        assert_eq!(own.notes.iter().filter(|n| n.contains("not understood")).count(), 3, "{:?}", own.notes);
        std::fs::write(dir.join("fighters.txt"), [0xff, 0xfe, 0, 1, b'|']).unwrap();
        assert!(read(&dir).fighters.is_empty());
    }
}
