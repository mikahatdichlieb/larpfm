use crate::{logos,stations::STATIONS, theme::{Theme, THEMES}, App};
use ratatui::{prelude::*, widgets::*};


fn mmss(s: u32) -> String {
    format!("{:02}:{:02}", s / 60, s % 60)
}

fn panel<'a>(t: &Theme, lines: Vec<Line<'a>>) -> Paragraph<'a> {
    Paragraph::new(lines)
        .style(Style::new().bg(t.panel))
        .block(Block::new().padding(Padding::new(2, 2, 1, 1)))
}

fn key<'a>(t: &Theme, k: &'a str, d: &'a str) -> Vec<Span<'a>> {
    vec![k.white().bold(), format!(" {d}   ").fg(t.dim)]
}

fn settings(f: &mut Frame, app: &App, t: &Theme) {
    let logo = logos::lines(app.logo, t.accent);
    let lh = logo.len() as u16;
    let h = THEMES.len() as u16 + 8;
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
        "esc".white().bold(), " back".fg(t.dim),
    ]));
    f.render_widget(panel(t, lines), a);
}

pub fn draw(f: &mut Frame, app: &App) {
    let t = &THEMES[app.theme];
    if app.settings {
        return settings(f, app, t);
    }
    let w = f.area().width.min(72);
    let n = STATIONS.len() as u16;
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
    let title = STATIONS.get(app.sel).copied().unwrap_or("nothing playing");
    let status = format!(
        "{} | volume {}%",
        if app.playing { "playing" } else { "paused" },
        app.volume
    );
    let inner = np.width.saturating_sub(4) as usize;
    let gap = inner.saturating_sub("NOW PLAYING".len() + status.len());
    f.render_widget(
        panel(t, vec![
            Line::from(vec![
                "NOW PLAYING".fg(t.accent),
                " ".repeat(gap).into(),
                status.white().bold(),
            ]),
            Line::from(format!("larpfm ♫ {title}").white()),
        ]),
        np,
    );
    let time = format!("{} / {}", mmss(app.elapsed), mmss(app.total));
    let bar = Rect::new(np.x + 2, np.y + 3, np.width.saturating_sub(4), 1);
    let [g, tm] = Layout::horizontal([Constraint::Min(1), Constraint::Length(time.len() as u16 + 1)])
        .areas(bar);
    f.render_widget(
        LineGauge::default()
            .ratio(app.elapsed as f64 / app.total as f64)
            .filled_symbol("█")
            .unfilled_symbol("█")
            .filled_style(Style::new().fg(t.accent))
            .unfilled_style(Style::new().fg(Color::Rgb(50, 50, 50)))
            .label(""),
        g,
    );
    f.render_widget(Paragraph::new(time.fg(t.accent)).alignment(Alignment::Right), tm);

    // stations
    if n > 0 {
    let mut lines = vec![Line::from("STATIONS".fg(t.accent))];
    for (i, name) in STATIONS.iter().enumerate() {
        lines.push(if i == app.sel {
            Line::from(vec!["▸ ".fg(t.accent), name.to_string().white().bold()])
        } else {
            Line::from(format!("  {name}").fg(t.dim))
        });
    }
    f.render_widget(panel(t, lines), st);
    }

    // controls
    let l1: Vec<Span> = [key(t, "space", "pause/resume"), key(t, "↑/↓", "station")].concat();
    let l2: Vec<Span> = [key(t, "←/→", "seek"), key(t, "+/-", "volume"), key(t, "s", "settings"), key(t, "m", "close"), key(t, "q", "quit")].concat();
    if app.menu {
        f.render_widget(
            panel(t, vec![Line::from("MENU".fg(t.accent)), l1.into(), l2.into()]),
            ct,
        );
    } else {
        f.render_widget(
            Paragraph::new(Line::from(vec!["m".white().bold(), " menu".fg(t.dim)]))
                .alignment(Alignment::Center),
            Rect::new(ct.x, ct.y + 1, ct.width, 1),
        );
    }
}
