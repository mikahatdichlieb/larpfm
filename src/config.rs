use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct Station {
    pub name: String,
    pub url: String,
}

#[derive(Deserialize)]
struct Stations {
    #[serde(default)]
    station: Vec<Station>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct State {
    pub theme: String,
    pub logo: String,
    pub volume: u8,
    pub station: usize,
    pub viz: String,
}

impl Default for State {
    fn default() -> Self {
        State { theme: "Claude".into(), logo: "Pixel".into(), volume: 100, station: 0, viz: "Off".into() }
    }
}

const SEED: &str = r#"# larpfm stations. `url` is any YouTube link, or a search such as
# ytdl://ytsearch1:your query   (plays the top result; swap in a real link to pin one).

[[station]]
name = "founder mode"
url = "ytdl://ytsearch1:deep focus coding music live"

[[station]]
name = "9-5 escape"
url = "ytdl://ytsearch1:lofi hip hop radio live"

[[station]]
name = "dark ambient for building at 3am"
url = "ytdl://ytsearch1:dark ambient music for deep work"
"#;

pub fn dir() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(std::env::temp_dir);
    base.join("larpfm")
}

pub fn stations_path() -> PathBuf {
    dir().join("stations.toml")
}

pub fn parse_stations(s: &str) -> Result<Vec<Station>, String> {
    toml::from_str::<Stations>(s).map(|s| s.station).map_err(|e| e.to_string())
}

/// Loads stations.toml, seeding it on first run. A bad file yields no stations plus a message.
pub fn load_stations() -> (Vec<Station>, Option<String>) {
    let p = stations_path();
    if !p.exists() {
        let _ = fs::create_dir_all(dir());
        let _ = fs::write(&p, SEED);
    }
    match fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|s| parse_stations(&s)) {
        Ok(v) if v.is_empty() => (v, Some(format!("no stations, add some to {}", p.display()))),
        Ok(v) => (v, None),
        Err(e) => (vec![], Some(format!("bad {}: {}", p.display(), e.lines().next().unwrap_or("")))),
    }
}

pub fn load_state() -> State {
    fs::read_to_string(dir().join("state.toml")).ok().and_then(|s| toml::from_str(&s).ok()).unwrap_or_default()
}

pub fn save_state(s: &State) {
    let _ = fs::create_dir_all(dir());
    if let Ok(t) = toml::to_string(s) {
        let _ = fs::write(dir().join("state.toml"), t);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_parses() {
        let v = parse_stations(SEED).unwrap();
        assert_eq!(v.len(), 3);
        assert_eq!(v[1].name, "9-5 escape");
    }

    #[test]
    fn bad_toml_errors() {
        assert!(parse_stations("[[station]]\nname = 1").is_err());
    }

    #[test]
    fn state_round_trip_and_partial() {
        let s = State { theme: "Nord".into(), logo: "Drip".into(), volume: 40, station: 2, viz: "Flame".into() };
        assert_eq!(toml::from_str::<State>(&toml::to_string(&s).unwrap()).unwrap(), s);
        assert_eq!(toml::from_str::<State>("volume = 5").unwrap().theme, "Claude");
    }
}
