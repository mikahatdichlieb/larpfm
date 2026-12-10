use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    os::unix::net::UnixStream,
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{
        Mutex,
        mpsc::{Receiver, channel},
    },
    time::{Duration, Instant},
};

#[derive(Debug, PartialEq)]
pub enum Ev {
    Loading,
    Time(f64),
    Duration(Option<f64>),
    Pause(bool),
    Title(String),
    Live(bool),
    Band(usize, f32),
    Error(String),
    Died,
}

static MPV: Mutex<Option<(u32, PathBuf)>> = Mutex::new(None);

/// Stops mpv and removes its socket; used by the signal thread, where `Drop` won't run.
pub fn shutdown() {
    if let Some((pid, path)) = MPV.lock().ok().and_then(|g| g.clone()) {
        let _ = Command::new("kill").arg(pid.to_string()).status();
        cleanup(&path);
    }
}

/// mpv audio filter: passes audio through untouched while 8 band-limited copies are measured
/// (astats) and logged by mpv on its stdout (the filter's own `file=-` output is block-buffered and arrives in
/// bursts, the log is not); a reader thread turns the log lines into `Ev::Band`.
fn graph() -> String {
    let n = crate::viz::BANDS;
    let outs: String = (0..n).map(|i| format!("[b{i}]")).collect();
    let mut g = format!("asplit={}[o]{outs};", n + 1);
    for (i, (lo, hi)) in crate::viz::EDGES.iter().enumerate() {
        g += &format!(
            "[b{i}]highpass=f={lo},lowpass=f={hi},astats=metadata=1:reset=1:measure_perchannel=none:measure_overall=RMS_level,\
             ametadata=mode=add:key=band:value={i},ametadata=mode=print,anullsink;"
        );
    }
    g + "[o]anull[out]"
}

fn analysis_af() -> String {
    format!("lavfi=[{}]", graph())
}

/// Parses mpv's log: an RMS line followed by the `band=N` line it belongs to, each prefixed
/// with `[ffmpeg] Parsed_ametadata_N: `.
fn parse_band(rms: &mut f32, line: &str) -> Option<Ev> {
    let line = line.rsplit(": ").next().unwrap_or(line);
    if let Some(v) = line.strip_prefix("lavfi.astats.Overall.RMS_level=") {
        *rms = v.trim().parse::<f32>().unwrap_or(-90.0).max(-90.0);
        None
    } else {
        line.strip_prefix("band=")?
            .trim()
            .parse()
            .ok()
            .map(|b| Ev::Band(b, *rms))
    }
}

pub struct Player {
    child: Child,
    sock: UnixStream,
    path: PathBuf,
    pub rx: Receiver<Ev>,
}

/// A fresh directory only we can enter (0700, created exclusively), holding mpv's control socket.
/// mpv's IPC can run commands, so the socket must not sit at a guessable path in a shared dir.
fn private_dir() -> Result<PathBuf, String> {
    use std::os::unix::fs::DirBuilderExt;
    let base = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos());
    for i in 0..20u32 {
        let dir = base.join(format!(
            "larpfm-{}-{}",
            std::process::id(),
            nanos.wrapping_add(i)
        ));
        match std::fs::DirBuilder::new().mode(0o700).create(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("could not create a private socket dir: {e}")),
        }
    }
    Err("could not create a private socket dir".into())
}

fn cleanup(path: &std::path::Path) {
    let _ = std::fs::remove_file(path);
    if let Some(d) = path.parent() {
        let _ = std::fs::remove_dir(d);
    }
}

fn on_path(bin: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(bin).is_file()))
}

pub fn parse(line: &str) -> Option<Ev> {
    let v: Value = serde_json::from_str(line).ok()?;
    match v["event"].as_str()? {
        "start-file" => Some(Ev::Loading),
        "end-file" if v["reason"] == "error" => Some(Ev::Error(
            v["file_error"]
                .as_str()
                .unwrap_or("playback failed")
                .to_string(),
        )),
        "property-change" => match v["name"].as_str()? {
            "time-pos" => v["data"].as_f64().map(Ev::Time),
            "duration" => Some(Ev::Duration(v["data"].as_f64())),
            "pause" => v["data"].as_bool().map(Ev::Pause),
            // YouTube live HLS URLs carry `source/yt_live_broadcast` and `/live/1`; VODs don't
            "stream-open-filename" => v["data"].as_str().map(|u| Ev::Live(u.contains("yt_live"))),
            "media-title" => v["data"]
                .as_str()
                .filter(|t| !t.contains("://"))
                .map(|t| Ev::Title(t.to_string())),
            _ => None,
        },
        _ => None,
    }
}

impl Player {
    pub fn start(volume: u8, analyse: bool) -> Result<Player, String> {
        for bin in ["mpv", "yt-dlp"] {
            if !on_path(bin) {
                return Err(format!("{bin} not found, install mpv and yt-dlp"));
            }
        }
        let dir = private_dir()?;
        let path = dir.join("mpv.sock");
        let mut child = Command::new("mpv")
            .args([
                "--no-video",
                "--msg-level=all=no,ffmpeg=v",
                "--term-status-msg=",
                "--idle=yes",
                "--force-window=no",
                "--ytdl-format=bestaudio/best",
            ])
            .arg(format!("--volume={volume}"))
            .args(analyse.then(analysis_af).map(|g| format!("--af={g}")))
            .arg(format!("--input-ipc-server={}", path.display()))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| {
                cleanup(&path);
                format!("could not start mpv: {e}")
            })?;
        let t0 = Instant::now();
        let sock = loop {
            if let Ok(s) = UnixStream::connect(&path) {
                break s;
            }
            if t0.elapsed() > Duration::from_secs(3) {
                let _ = child.kill();
                cleanup(&path);
                return Err("mpv did not start".into());
            }
            std::thread::sleep(Duration::from_millis(15));
        };
        *MPV.lock().unwrap() = Some((child.id(), path.clone()));
        let (tx, rx) = channel();
        if let Some(out) = child.stdout.take() {
            let tx = tx.clone();
            std::thread::spawn(move || {
                let mut rms = -90.0;
                // bytes, not lines(): one non-UTF-8 log line would otherwise end the loop for good
                for line in BufReader::new(out).split(b'\n').map_while(Result::ok) {
                    if let Some(e) = parse_band(&mut rms, &String::from_utf8_lossy(&line))
                        && tx.send(e).is_err()
                    {
                        return;
                    }
                }
            });
        }
        let reader = BufReader::new(sock.try_clone().map_err(|e| e.to_string())?);
        std::thread::spawn(move || {
            for line in reader.lines().map_while(Result::ok) {
                if let Some(e) = parse(&line)
                    && tx.send(e).is_err()
                {
                    return;
                }
            }
            let _ = tx.send(Ev::Died);
        });
        let mut p = Player {
            child,
            sock,
            path,
            rx,
        };
        for (i, name) in [
            "time-pos",
            "duration",
            "pause",
            "media-title",
            "stream-open-filename",
        ]
        .iter()
        .enumerate()
        {
            p.send(json!(["observe_property", i + 1, name]));
        }
        Ok(p)
    }

    fn send(&mut self, cmd: Value) {
        let _ = writeln!(self.sock, "{}", json!({ "command": cmd }));
    }

    pub fn stop(&mut self) {
        self.send(json!(["stop"]));
    }
    pub fn set_analysis(&mut self, on: bool) {
        let af = if on { analysis_af() } else { String::new() };
        self.send(json!(["set_property", "af", af]));
    }
    pub fn load(&mut self, url: &str) {
        self.send(json!(["loadfile", url, "replace"]));
        self.set_pause(false);
    }
    pub fn set_pause(&mut self, p: bool) {
        self.send(json!(["set_property", "pause", p]));
    }
    pub fn set_volume(&mut self, v: u8) {
        self.send(json!(["set_property", "volume", v]));
    }
    pub fn seek(&mut self, secs: i32) {
        self.send(json!(["seek", secs, "relative"]));
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        cleanup(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_band_lines() {
        let mut rms = -90.0;
        assert_eq!(
            parse_band(&mut rms, "frame:0    pts:1024    pts_time:0.02"),
            None
        );
        assert_eq!(
            parse_band(
                &mut rms,
                "[ffmpeg] Parsed_ametadata_5: lavfi.astats.Overall.RMS_level=-21.5"
            ),
            None
        );
        assert_eq!(
            parse_band(&mut rms, "[ffmpeg] Parsed_ametadata_5: band=3"),
            Some(Ev::Band(3, -21.5))
        );
        assert_eq!(
            parse_band(&mut rms, "lavfi.astats.Overall.RMS_level=-inf"),
            None
        );
        assert_eq!(parse_band(&mut rms, "band=0"), Some(Ev::Band(0, -90.0)));
    }

    #[test]
    fn parses_events() {
        assert_eq!(
            parse(r#"{"event":"property-change","id":1,"name":"time-pos","data":12.5}"#),
            Some(Ev::Time(12.5))
        );
        assert_eq!(
            parse(r#"{"event":"property-change","id":2,"name":"duration"}"#),
            Some(Ev::Duration(None))
        );
        assert_eq!(
            parse(r#"{"event":"property-change","id":3,"name":"pause","data":true}"#),
            Some(Ev::Pause(true))
        );
        assert_eq!(parse(r#"{"event":"start-file"}"#), Some(Ev::Loading));
        let live = r#"{"event":"property-change","name":"stream-open-filename","data":"edl://x/source/yt_live_broadcast/y"}"#;
        assert_eq!(parse(live), Some(Ev::Live(true)));
        let vod = r#"{"event":"property-change","name":"stream-open-filename","data":"edl://x/videoplayback/y"}"#;
        assert_eq!(parse(vod), Some(Ev::Live(false)));
        assert_eq!(
            parse(r#"{"event":"end-file","reason":"error","file_error":"nope"}"#),
            Some(Ev::Error("nope".into()))
        );
        assert_eq!(parse(r#"{"event":"end-file","reason":"eof"}"#), None);
        assert_eq!(parse("garbage"), None);
    }
}
