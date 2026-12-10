use crate::{logos, viz, theme::{Theme, THEMES}, App};
use ratatui::{prelude::*, widgets::*};


fn mmss(s: f64) -> String {
    let s = s.max(0.0) as u32;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}

fn panel<'a>(t: &Theme, lines: Vec<Line<'a>>) -> Paragraph<'a> {
    // an unset panel colour (System theme) would let the visual bleed through the text
    let bg = if t.panel == Color::Reset { Color::Black } else { t.panel };
    Paragraph::new(lines)
        .style(Style::new().bg(bg))
        .block(Block::new().padding(Padding::new(2, 2, 1, 1)))
}

fn key<'a>(t: &Theme, k: &'a str, d: &'a str) -> Vec<Span<'a>> {
    vec![k.white().bold(), format!(" {d}   ").fg(t.dim)]
}

fn blit_viz(f: &mut Frame, v: &viz::Viz) {
    let area = f.area();
    if v.cells.len() != area.width as usize * area.height as usize {
        return;
    }
    let buf = f.buffer_mut();
    for (i, &(c, col)) in v.cells.iter().enumerate() {
        if c != ' ' {
            let cell = &mut buf[(area.x + (i % area.width as usize) as u16, area.y + (i / area.width as usize) as u16)];
            cell.set_char(c).set_fg(col);
        }
    }
}

/// Clears the area first so visual characters under the panel don't show through.
fn draw_panel(f: &mut Frame, t: &Theme, lines: Vec<Line>, area: Rect) {
    f.render_widget(Clear, area);
    f.render_widget(panel(t, lines), area);
}

fn settings(f: &mut Frame, app: &App, t: &Theme) {
    let logo = logos::lines(app.logo, t.accent);
    let lh = logo.len() as u16;
    let h = THEMES.len() as u16 + 10;
    let show = f.area().height >= lh + 2 + h;
    let (lh, gap) = if show { (lh, 2) } else { (0, 0) };
    let col = Layout::vertical([Constraint::Length(lh + gap + h)])
        .flex(layout::Flex::Center)
        .split(f.area())[0];
    let [lg, _, a] = Layout::vertical([Constraint::Length(lh), Constraint::Length(gap), Constraint::Length(h)]).areas(col);
    if show {
        f.render_widget(Paragraph::new(logo).alignment(Alignment::Center), lg);
    }
    let a = Layout::horizontal([Constraint::Length(40)]).flex(layout::Flex::Center).split(a)[0];
    let mut lines = vec![
        Line::from("SETTINGS".fg(t.accent)),
        "".into(),
        Line::from(vec!["logo  ".fg(t.dim), "‹ ".fg(t.accent), logos::NAMES[app.logo].white().bold(), " ›".fg(t.accent)]),
        Line::from(vec!["visual ".fg(t.dim), "‹ ".fg(t.accent), viz::MODES[app.viz_mode].white().bold(), " ›".fg(t.accent), "  v".fg(t.dim)]),
        "".into(),
        Line::from("accent theme".fg(t.dim)),
    ];
    for (i, th) in THEMES.iter().enumerate() {
        let sel = i == app.theme;
        lines.push(Line::from(vec![
            if sel { "▸ ".fg(t.accent) } else { "  ".into() },
            "██ ".fg(th.accent),
            if sel { th.name.white().bold() } else { th.name.fg(t.dim) },
        ]));
    }
    lines.push("".into());
    lines.push(Line::from(vec![
        "↑/↓".white().bold(), " theme  ".fg(t.dim),
        "←/→".white().bold(), " logo  ".fg(t.dim),
        "v".white().bold(), " visual  ".fg(t.dim),
        "esc".white().bold(), " back".fg(t.dim),
    ]));
    draw_panel(f, t, lines, a);
}

pub fn draw(f: &mut Frame, app: &App) {
    let t = &THEMES[app.theme];
    blit_viz(f, &app.viz);
    if app.settings {
        return settings(f, app, t);
    }
    let w = f.area().width.min(72);
    let n = app.stations.len() as u16;
    let (sg, sh) = if n > 0 { (1, n + 4) } else { (0, 0) }; // no stations: hide the panel
    let lh = logos::rows(app.logo).len() as u16;
    let h = lh + 2 + 5 + sg + sh + 1 + 5;
    let col = Layout::vertical([Constraint::Length(h)])
        .flex(layout::Flex::Center)
        .split(f.area())[0];
    let col = Layout::horizontal([Constraint::Length(w)])
        .flex(layout::Flex::Center)
        .split(col)[0];
    let [lg, _, np, _, st, _, ct] = Layout::vertical([
        Constraint::Length(lh),
        Constraint::Length(2),
        Constraint::Length(5),
        Constraint::Length(sg),
        Constraint::Length(sh),
        Constraint::Length(1),
        Constraint::Length(5),
    ])
    .areas(col);

    f.render_widget(Paragraph::new(logos::lines(app.logo, t.accent)).alignment(Alignment::Center), lg);

    // now playing
    let state = if app.player.is_none() {
        "stopped"
    } else if app.loading {
        "loading"
    } else if app.paused {
        "paused"
    } else {
        "playing"
    };
    let status = format!("{state} | volume {}%", app.volume);
    let inner = np.width.saturating_sub(4) as usize;
    let gap = inner.saturating_sub("NOW PLAYING".len() + status.chars().count());
    let name = app.stations.get(app.sel).map_or("nothing playing", |s| s.name.as_str());
    let title = match &app.notice {
        Some(m) => m.clone().red(),
        None => name.to_string().white(),
    };
    let mut title = Line::from(title);
    if let (None, Some(tr)) = (&app.notice, &app.track) {
        title.push_span(format!("  ·  {tr}").fg(t.dim));
    }
    draw_panel(
        f,
        t,
        vec![Line::from(vec!["NOW PLAYING".fg(t.accent), " ".repeat(gap).into(), status.white().bold()]), title],
        np,
    );
    let bar = Rect::new(np.x + 2, np.y + 3, np.width.saturating_sub(4), 1);
    match app.duration {
        Some(d) if d > 0.0 => {
            let time = format!("{} / {}", mmss(app.time), mmss(d));
            let [g, tm] = Layout::horizontal([Constraint::Min(1), Constraint::Length(time.len() as u16 + 1)]).areas(bar);
            f.render_widget(
                LineGauge::default()
                    .ratio((app.time / d).clamp(0.0, 1.0))
                    .filled_symbol("█")
                    .unfilled_symbol("█")
                    .filled_style(Style::new().fg(t.accent))
                    .unfilled_style(Style::new().fg(Color::Rgb(50, 50, 50)))
                    .label(""),
                g,
            );
            f.render_widget(Paragraph::new(time.fg(t.accent)).alignment(Alignment::Right), tm);
        }
        _ if app.player.is_some() && app.notice.is_none() => {
            let live = if app.loading { "".into() } else { "● LIVE".fg(t.accent) };
            let el = if app.loading { String::new() } else { mmss(app.time) };
            f.render_widget(Paragraph::new(Line::from(vec![live, "  ".into(), el.fg(t.dim)])), bar);
        }
        _ => {}
    }

    // stations
    if n > 0 {
    let mut lines = vec![Line::from("STATIONS".fg(t.accent))];
    for (i, name) in app.stations.iter().map(|s| &s.name).enumerate() {
        lines.push(if i == app.sel {
            Line::from(vec!["▸ ".fg(t.accent), name.to_string().white().bold()])
        } else {
            Line::from(format!("  {name}").fg(t.dim))
        });
    }
    draw_panel(f, t, lines, st);
    }

    // controls
    let l1: Vec<Span> = [key(t, "space", "pause/resume"), key(t, "↑/↓", "station")].concat();
    let l2: Vec<Span> = [key(t, "←/→", "seek"), key(t, "+/-", "volume"), key(t, "s", "settings"), key(t, "m", "close"), key(t, "q", "quit")].concat();
    if app.menu {
        draw_panel(f, t, vec![Line::from("MENU".fg(t.accent)), l1.into(), l2.into()], ct);
    } else {
        f.render_widget(
            Paragraph::new(Line::from(vec!["m".white().bold(), " menu".fg(t.dim)]))
                .alignment(Alignment::Center),
            Rect::new(ct.x, ct.y + 1, ct.width, 1),
        );
    }
}
