mod config;
mod editor;
mod logos;
mod player;
mod theme;
mod ui;
mod viz;

use config::{State, Station};
use editor::{Editor, Form};
use player::{Ev, Player};
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use std::time::{Duration, Instant};

pub struct App {
    pub stations: Vec<Station>,
    pub sel: usize,
    pub volume: u8,
    pub menu: bool,
    pub settings: bool,
    pub theme: usize,
    pub logo: usize,
    pub player: Option<Player>,
    pub paused: bool,
    pub loading: bool,
    pub time: f64,
    pub duration: Option<f64>,
    pub live: bool,
    pub notice: Option<String>, // error or hint shown in place of the station name
    pub track: Option<String>,
    pub editor: Option<Editor>,
    pub viz: viz::Viz,
    pub viz_mode: usize,
    saved: State,
}

impl App {
    fn state(&self) -> State {
        State {
            theme: theme::THEMES[self.theme].name.into(),
            logo: logos::NAMES[self.logo].into(),
            volume: self.volume,
            station: self.sel,
            viz: viz::MODES[self.viz_mode].into(),
        }
    }

    fn save(&mut self) {
        let s = self.state();
        if s != self.saved {
            config::save_state(&s);
            self.saved = s;
        }
    }

    fn play(&mut self) {
        let (Some(p), Some(st)) = (self.player.as_mut(), self.stations.get(self.sel)) else {
            return;
        };
        p.load(&st.url);
        (
            self.loading,
            self.paused,
            self.time,
            self.duration,
            self.notice,
        ) = (true, false, 0.0, None, None);
        self.live = false;
        self.track = None;
    }

    fn set_viz(&mut self, mode: usize) {
        let was = self.viz_mode != 0;
        self.viz_mode = mode;
        if let (Some(p), true) = (self.player.as_mut(), was != (mode != 0)) {
            p.set_analysis(mode != 0);
        }
    }

    fn stop(&mut self) {
        if let Some(p) = self.player.as_mut() {
            p.stop();
        }
        (
            self.loading,
            self.time,
            self.duration,
            self.track,
            self.live,
        ) = (false, 0.0, None, None, false);
    }

    fn persist_stations(&mut self) {
        if let Err(e) = config::save_stations(&self.stations) {
            self.notice = Some(e);
        }
    }

    /// Keys for the stations screen. The editor is moved out of `self` while handled so the
    /// station list can be changed freely; it is put back unless the screen was closed.
    fn editor_key(&mut self, code: KeyCode, mods: KeyModifiers) {
        let Some(mut ed) = self.editor.take() else {
            return;
        };
        let n = self.stations.len();
        if let Some(f) = ed.form.as_mut() {
            match code {
                KeyCode::Esc => ed.form = None,
                KeyCode::Tab | KeyCode::BackTab | KeyCode::Up | KeyCode::Down => f.field ^= 1,
                KeyCode::Backspace => {
                    f.text().pop();
                }
                KeyCode::Char(c) if !mods.contains(KeyModifiers::CONTROL) => f.text().push(c),
                KeyCode::Enter if f.field == 0 => f.field = 1,
                KeyCode::Enter => match (f.name.trim(), config::normalize_url(&f.url)) {
                    ("", _) => (f.err, f.field) = (Some("name is empty".into()), 0),
                    (_, Err(e)) => f.err = Some(e),
                    (name, Ok(url)) => {
                        let st = Station {
                            name: name.to_string(),
                            url,
                        };
                        let idx = f.idx;
                        ed.form = None;
                        match idx {
                            Some(i) => {
                                let changed = self.stations[i] != st;
                                self.stations[i] = st;
                                self.persist_stations();
                                if i == self.sel && changed {
                                    self.play();
                                }
                            }
                            None => {
                                self.stations.push(st);
                                ed.sel = n;
                                self.persist_stations();
                                if n == 0 {
                                    self.sel = 0;
                                    self.play(); // first station: start playing
                                }
                            }
                        }
                    }
                },
                _ => {}
            }
            self.editor = Some(ed);
            return;
        }
        match code {
            KeyCode::Esc | KeyCode::Char('e') => return,
            KeyCode::Up if mods.contains(KeyModifiers::SHIFT) && ed.sel > 0 => {
                self.stations.swap(ed.sel, ed.sel - 1);
                self.sel = match self.sel {
                    s if s == ed.sel => s - 1,
                    s if s + 1 == ed.sel => s + 1,
                    s => s,
                };
                ed.sel -= 1;
                self.persist_stations();
            }
            KeyCode::Down if mods.contains(KeyModifiers::SHIFT) && ed.sel + 1 < n => {
                self.stations.swap(ed.sel, ed.sel + 1);
                self.sel = match self.sel {
                    s if s == ed.sel => s + 1,
                    s if s == ed.sel + 1 => s - 1,
                    s => s,
                };
                ed.sel += 1;
                self.persist_stations();
            }
            KeyCode::Up | KeyCode::Char('k') if n > 0 => ed.sel = (ed.sel + n - 1) % n,
            KeyCode::Down | KeyCode::Char('j') if n > 0 => ed.sel = (ed.sel + 1) % n,
            KeyCode::Char('a') => ed.form = Some(Form::new(None, "", "")),
            KeyCode::Enter if n > 0 => {
                let s = &self.stations[ed.sel];
                ed.form = Some(Form::new(Some(ed.sel), &s.name, &s.url));
            }
            KeyCode::Char('d') | KeyCode::Delete if n > 0 => {
                self.stations.remove(ed.sel);
                self.persist_stations();
                let was_playing = ed.sel == self.sel;
                if ed.sel < self.sel {
                    self.sel -= 1;
                }
                ed.sel = ed.sel.min(self.stations.len().saturating_sub(1));
                self.sel = self.sel.min(self.stations.len().saturating_sub(1));
                if self.stations.is_empty() {
                    self.stop();
                    self.notice =
                        Some("no stations, add one in the stations screen (e)".to_string());
                } else if was_playing {
                    self.play();
                }
            }
            _ => {}
        }
        self.editor = Some(ed);
    }

    fn drain(&mut self) {
        let evs: Vec<Ev> = self
            .player
            .as_ref()
            .map(|p| p.rx.try_iter().collect())
            .unwrap_or_default();
        for e in evs {
            match e {
                Ev::Loading => (self.loading, self.time, self.duration) = (true, 0.0, None),
                Ev::Time(t) => (self.time, self.loading, self.notice) = (t, false, None),
                Ev::Duration(d) => self.duration = d,
                Ev::Pause(p) => self.paused = p,
                Ev::Title(t) => self.track = Some(t),
                Ev::Live(l) => self.live = l,
                Ev::Band(b, db) => self.viz.feed(b, db),
                Ev::Error(m) => (self.loading, self.notice) = (false, Some(m)),
                Ev::Died => {
                    (self.player, self.loading, self.notice) =
                        (None, false, Some("mpv exited".into()))
                }
            }
        }
    }
}

fn main() -> std::io::Result<()> {
    let (stations, mut notice) = config::load_stations();
    let st = config::load_state();
    let mut app = App {
        sel: st.station.min(stations.len().saturating_sub(1)),
        volume: st.volume.min(100),
        theme: theme::THEMES
            .iter()
            .position(|t| t.name == st.theme)
            .unwrap_or(theme::DEFAULT),
        logo: logos::NAMES.iter().position(|n| *n == st.logo).unwrap_or(0),
        stations,
        menu: false,
        settings: false,
        player: None,
        paused: false,
        loading: false,
        time: 0.0,
        duration: None,
        live: false,
        notice: None,
        track: None,
        editor: None,
        viz: viz::Viz::new(),
        viz_mode: viz::MODES.iter().position(|m| *m == st.viz).unwrap_or(0),
        saved: st.clone(),
    };
    match Player::start(app.volume, app.viz_mode != 0) {
        Ok(p) => app.player = Some(p),
        Err(e) => notice = Some(e),
    }
    app.notice = notice;
    app.play(); // autoplay; a no-op without stations or mpv

    // Terminal closed (SIGHUP) or killed: the main loop may be stuck on a dead tty, so a
    // dedicated thread stops mpv and exits instead of relying on Drop.
    if let Ok(mut sigs) = signal_hook::iterator::Signals::new([
        signal_hook::consts::SIGHUP,
        signal_hook::consts::SIGTERM,
    ]) {
        std::thread::spawn(move || {
            if sigs.forever().next().is_some() {
                player::shutdown();
                std::process::exit(0);
            }
        });
    }
    let mut term = ratatui::init(); // also installs a panic hook that restores the terminal
    let mut last = Instant::now();
    loop {
        app.drain();
        let dt = last.elapsed().as_secs_f32();
        last = Instant::now();
        let size = term.size()?;
        app.viz.step(
            dt,
            size.width as usize,
            size.height as usize,
            app.viz_mode,
            theme::THEMES[app.theme].accent,
        );
        term.draw(|f| ui::draw(f, &app))?;
        if !event::poll(Duration::from_millis(50))? {
            continue;
        }
        let Event::Key(k) = event::read()? else {
            continue;
        };
        if k.kind != KeyEventKind::Press {
            continue;
        }
        let (n, nt, nl) = (app.stations.len(), theme::THEMES.len(), logos::NAMES.len());
        let typing = app.editor.as_ref().is_some_and(|e| e.form.is_some()); // q is just a letter then
        if (k.code == KeyCode::Char('q') && !typing)
            || (k.code == KeyCode::Char('c') && k.modifiers.contains(KeyModifiers::CONTROL))
        {
            break;
        }
        if app.editor.is_some() {
            app.editor_key(k.code, k.modifiers);
        } else if app.settings {
            match k.code {
                KeyCode::Up | KeyCode::Char('k') => app.theme = (app.theme + nt - 1) % nt,
                KeyCode::Down | KeyCode::Char('j') => app.theme = (app.theme + 1) % nt,
                KeyCode::Left | KeyCode::Char('h') => app.logo = (app.logo + nl - 1) % nl,
                KeyCode::Right | KeyCode::Char('l') => app.logo = (app.logo + 1) % nl,
                KeyCode::Char('v') => app.set_viz((app.viz_mode + 1) % viz::MODES.len()),
                KeyCode::Esc | KeyCode::Enter | KeyCode::Char('s') => app.settings = false,
                _ => {}
            }
        } else {
            match k.code {
                KeyCode::Char('s') => app.settings = true,
                KeyCode::Char('e') => app.editor = Some(Editor::default()),
                KeyCode::Char('m') | KeyCode::Esc => app.menu = !app.menu,
                KeyCode::Char(' ') => {
                    app.paused = !app.paused;
                    if let Some(p) = app.player.as_mut() {
                        p.set_pause(app.paused);
                    }
                }
                KeyCode::Up | KeyCode::Char('k') if n > 0 => {
                    app.sel = (app.sel + n - 1) % n;
                    app.play();
                }
                KeyCode::Down | KeyCode::Char('j') if n > 0 => {
                    app.sel = (app.sel + 1) % n;
                    app.play();
                }
                KeyCode::Left | KeyCode::Char('h') | KeyCode::Right | KeyCode::Char('l')
                    if app.duration.is_some() && !app.live =>
                {
                    let d = if matches!(k.code, KeyCode::Left | KeyCode::Char('h')) {
                        -10
                    } else {
                        10
                    };
                    if let Some(p) = app.player.as_mut() {
                        p.seek(d);
                    }
                }
                KeyCode::Char('+') | KeyCode::Char('=') | KeyCode::Char('-') => {
                    app.volume = if k.code == KeyCode::Char('-') {
                        app.volume.saturating_sub(5)
                    } else {
                        (app.volume + 5).min(100)
                    };
                    if let Some(p) = app.player.as_mut() {
                        p.set_volume(app.volume);
                    }
                }
                _ => {}
            }
        }
        app.save();
    }
    ratatui::restore();
    Ok(())
}
