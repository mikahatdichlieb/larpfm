use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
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
        State {
            theme: "Claude".into(),
            logo: "Pixel".into(),
            volume: 100,
            station: 0,
            viz: "Off".into(),
        }
    }
}

const SEED: &str = r#"# larpfm stations. `url` is any YouTube link, or a search such as
# ytdl://ytsearch1:your query   (plays the top result; swap in a real link to pin one).

[[station]]
name = "founder mode"
url = "ytdl://ytsearch1:deep focus coding music live"

[[station]]
name = "claude fm"
url = "https://www.youtube.com/watch?v=tRsQsTMvPNg"
"#;

/// Per-user config dir. No fallback to the shared temp dir: files there could be planted by others.
pub fn dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("larpfm"))
}

pub fn stations_path() -> Option<PathBuf> {
    dir().map(|d| d.join("stations.toml"))
}

pub fn parse_stations(s: &str) -> Result<Vec<Station>, String> {
    toml::from_str::<Stations>(s)
        .map(|s| {
            s.station
                .into_iter()
                .map(|mut st| {
                    // a bare `ytsearch1:query` written by hand needs the prefix mpv expects
                    if st.url.trim().starts_with("ytsearch") {
                        st.url = format!("ytdl://{}", st.url.trim());
                    }
                    st
                })
                .collect()
        })
        .map_err(|e| e.to_string())
}

/// Loads stations.toml, seeding it on first run. A bad file yields no stations plus a message.
pub fn load_stations() -> (Vec<Station>, Option<String>) {
    let (Some(d), Some(p)) = (dir(), stations_path()) else {
        return (
            vec![],
            Some("HOME is not set, cannot find the stations file".into()),
        );
    };
    if !p.exists() {
        let _ = fs::create_dir_all(&d);
        let _ = fs::write(&p, SEED);
    }
    match fs::read_to_string(&p)
        .map_err(|e| e.to_string())
        .and_then(|s| parse_stations(&s))
    {
        Ok(v) if v.is_empty() => (v, Some(format!("no stations, add some to {}", p.display()))),
        Ok(v) => (v, None),
        Err(e) => (
            vec![],
            Some(format!(
                "bad {}: {}",
                p.display(),
                e.lines().next().unwrap_or("")
            )),
        ),
    }
}

#[derive(Serialize)]
struct StationsRef<'a> {
    station: &'a [Station],
}

/// Rewrites stations.toml (hand-written comments are not preserved).
pub fn save_stations(v: &[Station]) -> Result<(), String> {
    let (Some(d), Some(p)) = (dir(), stations_path()) else {
        return Err("HOME is not set, cannot save stations".into());
    };
    let body = toml::to_string(&StationsRef { station: v }).map_err(|e| e.to_string())?;
    let _ = fs::create_dir_all(&d);
    let text = format!(
        "# larpfm stations, managed from the stations screen (e in the menu).\n# url: a YouTube link, or ytsearch1:your query\n\n{body}"
    );
    fs::write(p, text).map_err(|e| format!("could not save stations: {e}"))
}

/// Accepts links and `ytsearch` queries; the latter get the `ytdl://` prefix mpv needs.
pub fn normalize_url(s: &str) -> Result<String, String> {
    let s = s.trim();
    if s.is_empty() {
        Err("url is empty".into())
    } else if s.starts_with("ytsearch") {
        Ok(format!("ytdl://{s}"))
    } else if s.contains("://") {
        Ok(s.into())
    } else {
        Err("url must start with https:// (or ytsearch1:your query)".into())
    }
}

pub fn load_state() -> State {
    dir()
        .and_then(|d| fs::read_to_string(d.join("state.toml")).ok())
        .and_then(|s| toml::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_state(s: &State) {
    let Some(d) = dir() else { return };
    let _ = fs::create_dir_all(&d);
    if let Ok(t) = toml::to_string(s) {
        let _ = fs::write(d.join("state.toml"), t);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_parses() {
        let v = parse_stations(SEED).unwrap();
        assert_eq!(v.len(), 2);
        assert_eq!(v[1].name, "claude fm");
    }

    #[test]
    fn urls_are_normalized() {
        assert_eq!(
            normalize_url(" https://youtu.be/x "),
            Ok("https://youtu.be/x".into())
        );
        assert_eq!(
            normalize_url("ytsearch1:lofi"),
            Ok("ytdl://ytsearch1:lofi".into())
        );
        assert!(normalize_url("youtube.com/x").is_err());
        assert!(normalize_url("  ").is_err());
    }

    #[test]
    fn saved_stations_parse_back() {
        let v = vec![Station {
            name: "a \"quoted\" one".into(),
            url: "https://x.y/z".into(),
        }];
        let body = toml::to_string(&StationsRef { station: &v }).unwrap();
        assert_eq!(parse_stations(&body).unwrap(), v);
    }

    #[test]
    fn bare_search_urls_get_the_mpv_prefix() {
        let v = parse_stations("[[station]]\nname = \"x\"\nurl = \"ytsearch1:lofi\"").unwrap();
        assert_eq!(v[0].url, "ytdl://ytsearch1:lofi");
    }

    #[test]
    fn bad_toml_errors() {
        assert!(parse_stations("[[station]]\nname = 1").is_err());
    }

    #[test]
    fn state_round_trip_and_partial() {
        let s = State {
            theme: "Nord".into(),
            logo: "Drip".into(),
            volume: 40,
            station: 2,
            viz: "Flame".into(),
        };
        assert_eq!(
            toml::from_str::<State>(&toml::to_string(&s).unwrap()).unwrap(),
            s
        );
        assert_eq!(
            toml::from_str::<State>("volume = 5").unwrap().theme,
            "Claude"
        );
    }
}
