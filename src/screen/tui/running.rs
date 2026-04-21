use std::time::{Duration, Instant};

use ratatui::{
    crossterm::event::KeyCode,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, Paragraph},
    Frame,
};

use super::App;

pub fn on_running(app: &mut App, key: KeyCode) {
    if matches!(key, KeyCode::Char('q') | KeyCode::Esc) {
        app.quit = true;
    }
}

pub fn draw_running(app: &App, f: &mut Frame) {
    let area = f.area();
    let chunks = Layout::vertical([
        Constraint::Length(3),
        Constraint::Fill(1),
        Constraint::Length(2),
    ]).split(area);

    let title = app.node.as_ref()
        .and_then(|s| s.try_read().ok())
        .map(|s| format!(" Pizza Factory — {} [EN COURS]", s.addr))
        .unwrap_or_else(|| " Pizza Factory — [EN COURS]".into());

    f.render_widget(
        Paragraph::new(title)
            .style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))
            .block(Block::default().borders(Borders::ALL)),
        chunks[0],
    );

    let body = Layout::horizontal([
        Constraint::Percentage(38),
        Constraint::Percentage(32),
        Constraint::Percentage(30),
    ]).split(chunks[1]);

    draw_network(app, f, body[0]);
    draw_recipes(app, f, body[1]);
    draw_logs(app, f, body[2]);

    f.render_widget(
        Paragraph::new("  q / Echap: quitter").style(Style::default().fg(Color::DarkGray)),
        chunks[2],
    );
}

fn draw_network(app: &App, f: &mut Frame, area: Rect) {
    let Ok(s) = app.node.as_ref().and_then(|n| n.try_read().ok()).ok_or(()) else {
        f.render_widget(Block::default().title(" Reseau ").borders(Borders::ALL), area);
        return;
    };

    let now        = Instant::now();
    let dead_after = Duration::from_secs(10);
    let mut items: Vec<ListItem> = vec![];

    items.push(ListItem::new(Line::from(vec![
        Span::raw("  "),
        Span::styled("* ", Style::default().fg(Color::Green)),
        Span::styled(format!("{} (local)", s.addr), Style::default().add_modifier(Modifier::BOLD)),
    ])));
    if !s.capabilities.is_empty() {
        items.push(ListItem::new(Span::styled(
            format!("    caps:    {}", s.capabilities.join(", ")),
            Style::default().fg(Color::Green),
        )));
    }
    items.push(ListItem::new(""));

    let mut peers: Vec<(&String, _)> = s.peers.iter().collect();
    peers.sort_by_key(|(a, _)| a.as_str());

    for (addr, info) in &peers {
        let (alive, age) = match info.last_seen {
            None    => (false, "jamais vu".to_string()),
            Some(t) => {
                let d = now.duration_since(t);
                let txt = if d.as_secs() > 0 {
                    format!("{:.1}s", d.as_secs_f64())
                } else {
                    format!("{}ms", d.as_millis())
                };
                (d < dead_after, txt)
            }
        };

        let (bullet, b_style, a_style) = if alive {
            ("* ", Style::default().fg(Color::Green), Style::default().fg(Color::Gray))
        } else {
            ("X ", Style::default().fg(Color::Red),   Style::default().fg(Color::DarkGray))
        };

        items.push(ListItem::new(Line::from(vec![
            Span::raw("  "),
            Span::styled(bullet, b_style),
            Span::raw(addr.as_str().to_owned()),
            Span::styled(format!("  ({})", age), Style::default().fg(Color::DarkGray)),
        ])));

        let caps_txt = if info.capabilities.is_empty() {
            "    caps:    (inconnues)".to_string()
        } else {
            format!("    caps:    {}", info.capabilities.join(", "))
        };
        items.push(ListItem::new(Span::styled(caps_txt, a_style)));
        items.push(ListItem::new(""));
    }

    let title = format!(" Reseau ({} peer{}) ", peers.len(), if peers.len() == 1 { "" } else { "s" });
    f.render_widget(
        List::new(items).block(Block::default().title(title).borders(Borders::ALL)),
        area,
    );
}

fn draw_recipes(app: &App, f: &mut Frame, area: Rect) {
    let Ok(s) = app.node.as_ref().and_then(|n| n.try_read().ok()).ok_or(()) else {
        f.render_widget(Block::default().title(" Recettes ").borders(Borders::ALL), area);
        return;
    };

    let mut names: Vec<&String> = s.recipes.keys().collect();
    names.sort();

    let mut items: Vec<ListItem> = vec![];
    for name in names {
        let name_style = if name.contains(" remix") {
            Style::default().fg(Color::Yellow)
        } else {
            Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)
        };
        items.push(ListItem::new(Span::styled(name.clone(), name_style)));

        if let Some(steps) = s.recipes.get(name) {
            for step in steps {
                items.push(ListItem::new(
                    Span::styled(format!("  {step}"), Style::default().fg(Color::Gray))
                ));
            }
        }
        items.push(ListItem::new(""));
    }

    let title = format!(" Recettes ({}) ", s.recipes.len());
    f.render_widget(
        List::new(items).block(Block::default().title(title).borders(Borders::ALL)),
        area,
    );
}

fn draw_logs(app: &App, f: &mut Frame, area: Rect) {
    let h = area.height.saturating_sub(2) as usize;
    let start = app.logs.len().saturating_sub(h);
    let items: Vec<ListItem> = app.logs[start..]
        .iter()
        .map(|l| ListItem::new(l.as_str()))
        .collect();

    f.render_widget(
        List::new(items)
            .block(Block::default().title(" Logs ").borders(Borders::ALL))
            .style(Style::default().fg(Color::Gray)),
        area,
    );
}
