use ratatui::{
    crossterm::event::KeyCode,
    layout::{Constraint, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem},
    Frame,
};

use super::{App, Screen};

pub fn on_menu(app: &mut App, key: KeyCode) {
    match key {
        KeyCode::Esc | KeyCode::Char('q') => app.quit = true,
        KeyCode::Up   | KeyCode::Char('k') => { if app.menu_idx > 0 { app.menu_idx -= 1; } }
        KeyCode::Down | KeyCode::Char('j') => { if app.menu_idx < 1 { app.menu_idx += 1; } }
        KeyCode::Enter | KeyCode::Char(' ') => match app.menu_idx {
            0 => app.screen = Screen::Setup,
            1 => app.screen = Screen::Client,
            _ => {}
        },
        _ => {}
    }
}

pub fn draw_menu(app: &App, f: &mut Frame) {
    let area = f.area();
    let vert = Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(10),
        Constraint::Fill(1),
    ]).split(area);
    let horiz = Layout::horizontal([
        Constraint::Fill(1),
        Constraint::Length(40),
        Constraint::Fill(1),
    ]).split(vert[1]);

    let items: Vec<ListItem> = [
        ("Demarrer un noeud", "Configure et lance un noeud du reseau"),
        ("Mode client",       "Envoie des commandes a un noeud existant"),
    ].iter().enumerate().map(|(i, (label, hint))| {
        let selected = i == app.menu_idx;
        let style = if selected {
            Style::default().bg(Color::Cyan).fg(Color::Black).add_modifier(Modifier::BOLD)
        } else {
            Style::default()
        };
        let marker = if selected { "> " } else { "  " };
        ListItem::new(vec![
            Line::from(Span::styled(format!("{marker}{label}"), style)),
            Line::from(Span::styled(format!("   {hint}"), Style::default().fg(Color::DarkGray))),
            Line::from(""),
        ])
    }).collect();

    f.render_widget(
        List::new(items)
            .block(Block::default()
                .title(" Pizza Factory ")
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Yellow))),
        horiz[1],
    );
}
