use crate::{
    App, logos,
    theme::{THEMES, Theme},
    viz,
};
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
    let bg = if t.panel == Color::Reset {
        Color::Black
    } else {
        t.panel
    };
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
            let cell = &mut buf[(
                area.x + (i % area.width as usize) as u16,
                area.y + (i / area.width as usize) as u16,
            )];
            cell.set_char(c).set_fg(col);
        }
    }
}

/// Clears the area first so visual characters under the panel don't show through.
fn draw_panel(f: &mut Frame, t: &Theme, lines: Vec<Line>, area: Rect) {
    f.render_widget(Clear, area);
    f.render_widget(panel(t, lines), area);
}

fn clip(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        s.chars().take(n.saturating_sub(1)).collect::<String>() + "…"
    }
}

fn tail(s: &str, n: usize) -> String {
    let c = s.chars().count();
    s.chars().skip(c.saturating_sub(n)).collect()
}

fn editor(f: &mut Frame, app: &App, t: &Theme) {
    let Some(ed) = app.editor.as_ref() else {
        return;
    };
    let w = f.area().width.min(72);
    let inner = w.saturating_sub(4) as usize;
    let mut lines: Vec<Line> = vec![];
    if let Some(form) = &ed.form {
        lines.push(Line::from(
            if form.idx.is_some() {
                "EDIT STATION"
            } else {
                "ADD STATION"
            }
            .fg(t.accent),
        ));
        lines.push("".into());
        for (i, (label, text)) in [("name", &form.name), ("url ", &form.url)]
            .into_iter()
            .enumerate()
        {
            let mut spans = vec![
                format!("{label}  ").fg(t.dim),
                tail(text, inner.saturating_sub(8)).white(),
            ];
            if form.field == i {
                spans.push("▏".fg(t.accent));
            }
            lines.push(Line::from(spans));
        }
        lines.push("".into());
        lines.push(match &form.err {
            Some(e) => Line::from(clip(e, inner).red()),
            None => "".into(),
        });
        lines.push(Line::from(vec![
            "tab".white().bold(),
            " switch   ".fg(t.dim),
            "enter".white().bold(),
            " next/save   ".fg(t.dim),
            "esc".white().bold(),
            " cancel".fg(t.dim),
        ]));
    } else {
        lines.push(Line::from("STATIONS".fg(t.accent)));
        lines.push("".into());
        if app.stations.is_empty() {
            lines.push(Line::from("no stations yet, press a to add one".fg(t.dim)));
        }
        let rows = (f.area().height as usize).saturating_sub(10).max(3);
        let start = (ed.sel + 1).saturating_sub(rows);
        let name_w = 22.min(inner / 2);
        for (i, st) in app.stations.iter().enumerate().skip(start).take(rows) {
            let sel = i == ed.sel;
            let playing = if i == app.sel { "♫ " } else { "  " };
            lines.push(Line::from(vec![
                if sel {
                    "▸ ".fg(t.accent)
                } else {
                    "  ".into()
                },
                playing.fg(t.accent),
                format!("{:<name_w$} ", clip(&st.name, name_w)).fg(if sel {
                    Color::White
                } else {
                    t.dim
                }),
                clip(&st.url, inner.saturating_sub(name_w + 5)).fg(t.dim),
            ]));
        }
        lines.push("".into());
        lines.push(Line::from(vec![
            "a".white().bold(),
            " add   ".fg(t.dim),
            "enter".white().bold(),
            " edit   ".fg(t.dim),
            "d".white().bold(),
            " delete   ".fg(t.dim),
            "⇧↑/↓".white().bold(),
            " move   ".fg(t.dim),
            "esc".white().bold(),
            " back".fg(t.dim),
        ]));
    }
    let h = lines.len() as u16 + 2;
    let a = Layout::vertical([Constraint::Length(h)])
        .flex(layout::Flex::Center)
        .split(f.area())[0];
    let a = Layout::horizontal([Constraint::Length(w)])
        .flex(layout::Flex::Center)
        .split(a)[0];
    draw_panel(f, t, lines, a);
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
    let [lg, _, a] = Layout::vertical([
        Constraint::Length(lh),
        Constraint::Length(gap),
        Constraint::Length(h),
    ])
    .areas(col);
    if show {
        f.render_widget(Paragraph::new(logo).alignment(Alignment::Center), lg);
    }
    let a = Layout::horizontal([Constraint::Length(40)])
        .flex(layout::Flex::Center)
        .split(a)[0];
    let mut lines = vec![
        Line::from("SETTINGS".fg(t.accent)),
        "".into(),
        Line::from(vec![
            "logo  ".fg(t.dim),
            "‹ ".fg(t.accent),
            logos::NAMES[app.logo].white().bold(),
            " ›".fg(t.accent),
        ]),
        Line::from(vec![
            "visual ".fg(t.dim),
            "‹ ".fg(t.accent),
            viz::MODES[app.viz_mode].white().bold(),
            " ›".fg(t.accent),
            "  v".fg(t.dim),
        ]),
        "".into(),
        Line::from("accent theme".fg(t.dim)),
    ];
    for (i, th) in THEMES.iter().enumerate() {
        let sel = i == app.theme;
        lines.push(Line::from(vec![
            if sel {
                "▸ ".fg(t.accent)
            } else {
                "  ".into()
            },
            "██ ".fg(th.accent),
            if sel {
                th.name.white().bold()
            } else {
                th.name.fg(t.dim)
            },
        ]));
    }
    lines.push("".into());
    lines.push(Line::from(vec![
        "↑/↓".white().bold(),
        " theme  ".fg(t.dim),
        "←/→".white().bold(),
        " logo  ".fg(t.dim),
        "v".white().bold(),
        " visual  ".fg(t.dim),
        "esc".white().bold(),
        " back".fg(t.dim),
    ]));
    draw_panel(f, t, lines, a);
}

pub fn draw(f: &mut Frame, app: &App) {
    let t = &THEMES[app.theme];
    blit_viz(f, &app.viz);
    if app.editor.is_some() {
        return editor(f, app, t);
    }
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

    f.render_widget(
        Paragraph::new(logos::lines(app.logo, t.accent)).alignment(Alignment::Center),
        lg,
    );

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
    let name = app
        .stations
        .get(app.sel)
        .map_or("nothing playing", |s| s.name.as_str());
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
        vec![
            Line::from(vec![
                "NOW PLAYING".fg(t.accent),
                " ".repeat(gap).into(),
                status.white().bold(),
            ]),
            title,
        ],
        np,
    );
    let bar = Rect::new(np.x + 2, np.y + 3, np.width.saturating_sub(4), 1);
    // (progress, label): live streams have no duration, so a full bar and just "LIVE"
    let progress = match app.duration {
        _ if app.live && app.player.is_some() && app.notice.is_none() && !app.loading => {
            Some((1.0, "● LIVE".to_string()))
        }
        Some(d) if d > 0.0 => Some((
            (app.time / d).clamp(0.0, 1.0),
            format!("{} / {}", mmss(app.time), mmss(d)),
        )),
        _ if app.player.is_some() && app.notice.is_none() && !app.loading => {
            Some((1.0, "● LIVE".to_string()))
        }
        _ => None,
    };
    if let Some((ratio, label)) = progress {
        let [g, tm] = Layout::horizontal([
            Constraint::Min(1),
            Constraint::Length(label.chars().count() as u16 + 1),
        ])
        .areas(bar);
        f.render_widget(
            LineGauge::default()
                .ratio(ratio)
                .filled_symbol("█")
                .unfilled_symbol("█")
                .filled_style(Style::new().fg(t.accent))
                .unfilled_style(Style::new().fg(Color::Rgb(50, 50, 50)))
                .label(""),
            g,
        );
        f.render_widget(
            Paragraph::new(label.fg(t.accent)).alignment(Alignment::Right),
            tm,
        );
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
    let l1: Vec<Span> = [
        key(t, "space", "pause/resume"),
        key(t, "↑/↓", "station"),
        key(t, "e", "edit stations"),
    ]
    .concat();
    let l2: Vec<Span> = [
        key(t, "←/→", "seek"),
        key(t, "+/-", "volume"),
        key(t, "s", "settings"),
        key(t, "m", "close"),
        key(t, "q", "quit"),
    ]
    .concat();
    if app.menu {
        draw_panel(
            f,
            t,
            vec![Line::from("MENU".fg(t.accent)), l1.into(), l2.into()],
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
