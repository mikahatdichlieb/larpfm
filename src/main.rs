mod stations;
mod logos;
mod theme;
mod ui;

use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use std::time::{Duration, Instant};

pub struct App {
    pub sel: usize,
    pub playing: bool,
    pub volume: u8,
    pub elapsed: u32,
    pub total: u32,
    pub menu: bool,
    pub settings: bool,
    pub theme: usize,
    pub logo: usize,
}

fn main() -> std::io::Result<()> {
    let mut app = App { sel: 0, playing: true, volume: 100, elapsed: 0, total: 3600, menu: false, settings: false, theme: theme::DEFAULT, logo: 0 };
    let mut term = ratatui::init(); // also installs a panic hook that restores the terminal
    let mut last = Instant::now();
    let n = stations::STATIONS.len();
    loop {
        term.draw(|f| ui::draw(f, &app))?;
        if event::poll(Duration::from_millis(50))? {
            if let Event::Key(k) = event::read()? {
                if k.kind != KeyEventKind::Press {
                    continue;
                }
                let nt = theme::THEMES.len();
                let nl = logos::NAMES.len();
                if app.settings {
                    match k.code {
                        KeyCode::Char('q') => break,
                        KeyCode::Up | KeyCode::Char('k') if n > 0 => app.theme = (app.theme + nt - 1) % nt,
                        KeyCode::Down | KeyCode::Char('j') => app.theme = (app.theme + 1) % nt,
                        KeyCode::Left | KeyCode::Char('h') => app.logo = (app.logo + nl - 1) % nl,
                        KeyCode::Right | KeyCode::Char('l') => app.logo = (app.logo + 1) % nl,
                        KeyCode::Esc | KeyCode::Enter | KeyCode::Char('s') => app.settings = false,
                        _ => {}
                    }
                    continue;
                }
                match k.code {
                    KeyCode::Char('s') => app.settings = true,
                    KeyCode::Char('q') => break,
                    KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => break,
                    KeyCode::Char('m') | KeyCode::Esc => app.menu = !app.menu,
                    KeyCode::Char(' ') => app.playing = !app.playing,
                    KeyCode::Up | KeyCode::Char('k') if n > 0 => (app.sel, app.elapsed, app.playing) = ((app.sel + n - 1) % n, 0, true),
                    KeyCode::Down | KeyCode::Char('j') if n > 0 => (app.sel, app.elapsed, app.playing) = ((app.sel + 1) % n, 0, true),
                    KeyCode::Left | KeyCode::Char('h') => app.elapsed = app.elapsed.saturating_sub(10),
                    KeyCode::Right | KeyCode::Char('l') => app.elapsed = (app.elapsed + 10).min(app.total),
                    KeyCode::Char('+') | KeyCode::Char('=') => app.volume = (app.volume + 5).min(100),
                    KeyCode::Char('-') => app.volume = app.volume.saturating_sub(5),
                    _ => {}
                }
            }
        }
        if last.elapsed() >= Duration::from_secs(1) {
            last = Instant::now();
            if app.playing && app.elapsed < app.total {
                app.elapsed += 1;
            }
        }
    }
    ratatui::restore();
    Ok(())
}
