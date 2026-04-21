use std::sync::Arc;
use std::time::Duration;

use ratatui::{
    crossterm::event::KeyCode,
    layout::{Constraint, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
    Frame,
};

use tokio::runtime::Handle;

use super::{App, Focus, Screen, CAPS, CAP_COLS, cursor, focused_block};

pub fn on_setup(app: &mut App, key: KeyCode) {
    match key {
        KeyCode::Esc => app.quit = true,

        KeyCode::Tab => app.focus = match app.focus {
            Focus::Host      => Focus::Caps,
            Focus::Caps      => Focus::CustomCap,
            Focus::CustomCap => Focus::Peers,
            Focus::Peers     => Focus::Recipes,
            Focus::Recipes   => Focus::Host,
        },
        KeyCode::BackTab => app.focus = match app.focus {
            Focus::Host      => Focus::Recipes,
            Focus::Caps      => Focus::Host,
            Focus::CustomCap => Focus::Caps,
            Focus::Peers     => Focus::CustomCap,
            Focus::Recipes   => Focus::Peers,
        },

        KeyCode::Right if app.focus == Focus::Caps => {
            if app.cap_idx + 1 < CAPS.len() { app.cap_idx += 1; }
        }
        KeyCode::Left if app.focus == Focus::Caps => {
            if app.cap_idx > 0 { app.cap_idx -= 1; }
        }
        KeyCode::Down if app.focus == Focus::Caps => {
            let n = app.cap_idx + CAP_COLS;
            if n < CAPS.len() { app.cap_idx = n; }
        }
        KeyCode::Up if app.focus == Focus::Caps => {
            if app.cap_idx >= CAP_COLS { app.cap_idx -= CAP_COLS; }
        }
        KeyCode::Char(' ') if app.focus == Focus::Caps => {
            app.caps[app.cap_idx] = !app.caps[app.cap_idx];
        }

        KeyCode::Enter if app.focus == Focus::Peers => {
            let s = app.peer_buf.trim().to_string();
            if !s.is_empty() && !app.peers.contains(&s) { app.peers.push(s); }
            app.peer_buf.clear();
        }
        KeyCode::Delete if app.focus == Focus::Peers => {
            if app.peer_buf.is_empty() { app.peers.pop(); } else { app.peer_buf.pop(); }
        }

        KeyCode::Enter if app.focus == Focus::CustomCap => {
            let s = app.custom_buf.trim().to_string();
            if !s.is_empty() && !app.custom_caps.contains(&s) { app.custom_caps.push(s); }
            app.custom_buf.clear();
        }
        KeyCode::Delete if app.focus == Focus::CustomCap => {
            if app.custom_buf.is_empty() { app.custom_caps.pop(); } else { app.custom_buf.pop(); }
        }

        KeyCode::F(5)                                   => launch(app),
        KeyCode::Enter if app.focus == Focus::Host      => launch(app),
        KeyCode::Enter if app.focus == Focus::Recipes   => launch(app),

        KeyCode::Backspace => match app.focus {
            Focus::Host      => { app.host.pop(); }
            Focus::CustomCap => { app.custom_buf.pop(); }
            Focus::Peers     => { app.peer_buf.pop(); }
            Focus::Recipes   => { app.recipes.pop(); }
            Focus::Caps      => {}
        },
        KeyCode::Char(c) => match app.focus {
            Focus::Host      => app.host.push(c),
            Focus::CustomCap => app.custom_buf.push(c),
            Focus::Peers     => app.peer_buf.push(c),
            Focus::Recipes   => app.recipes.push(c),
            Focus::Caps      => {}
        },
        _ => {}
    }
}

pub fn launch(app: &mut App) {
    use crate::network::node::{NodeState, parse_recipes};
    use crate::network::cbor::parse_addr;
    use crate::core::start_node_with_state;
    use crate::cli::StartArgs;

    let caps = app.selected_caps();
    if caps.is_empty() { app.log("Selectionne au moins une capability"); return; }

    let host: std::net::SocketAddr = match app.host.trim().parse() {
        Ok(a) => a,
        Err(_) => { app.log(format!("Host invalide: {}", app.host)); return; }
    };

    let peers: Vec<std::net::SocketAddr> = app.peers.iter()
        .filter_map(|p| p.parse().ok()).collect();

    let recipes_path = app.recipes.trim().to_string();
    let recipes_file = if recipes_path.is_empty() { None }
                       else { Some(std::path::PathBuf::from(&recipes_path)) };

    let Ok((host_str, port)) = parse_addr(&host.to_string()) else {
        app.log("Erreur parse addr"); return;
    };

    let recipes = match &recipes_file {
        Some(p) => match parse_recipes(p.to_str().unwrap_or("")) {
            Ok(r) => r,
            Err(e) => { app.log(format!("Erreur recettes: {e}")); return; }
        },
        None => Default::default(),
    };

    let state = Arc::new(tokio::sync::RwLock::new(
        NodeState::new(&host_str, port, caps.clone(), recipes)
    ));

    {
        let state2 = state.clone();
        let peer_strs: Vec<String> = peers.iter().map(|p| p.to_string()).collect();
        Handle::current().spawn(async move {
            let mut s = state2.write().await;
            for addr in peer_strs { s.peers.entry(addr).or_default(); }
        });
    }

    app.node = Some(state.clone());
    app.screen = Screen::Running;
    app.log(format!("Node demarre sur {host}"));
    for c in caps.iter()  { app.log(format!("  cap: {c}")); }
    let peers_log = app.peers.clone();
    for p in peers_log { app.log(format!("  peer: {p}")); }

    let args = StartArgs {
        host,
        capabilities: caps,
        recipes_file,
        peer: peers,
        gossip_interval: Duration::from_secs(2),
        gossip_rate: 1.0,
        refresh_delay:   Duration::from_secs(5),
        refresh_timeout: Duration::from_secs(30),
    };

    Handle::current().spawn(async move {
        if let Err(e) = start_node_with_state(args, state).await {
            eprintln!("Node error: {e}");
        }
    });
}

pub fn draw_setup(app: &App, f: &mut Frame) {
    let area = f.area();
    let chunks = Layout::vertical([
        Constraint::Length(3),
        Constraint::Length(3),
        Constraint::Length(8),
        Constraint::Length(5),
        Constraint::Length(3),
        Constraint::Length(2),
        Constraint::Fill(1),
    ]).split(area);

    f.render_widget(
        Paragraph::new(" Pizza Factory — Configuration du noeud")
            .style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))
            .block(Block::default().borders(Borders::ALL)),
        chunks[0],
    );

    f.render_widget(
        Paragraph::new(format!(" {}{}", app.host, cursor(app.focus == Focus::Host)))
            .block(focused_block(" Host ", app.focus == Focus::Host)),
        chunks[1],
    );

    let caps_row = Layout::horizontal([
        Constraint::Percentage(67),
        Constraint::Percentage(33),
    ]).split(chunks[2]);

    f.render_widget(
        Paragraph::new(caps_grid(app))
            .block(focused_block(
                " Capabilities — fleches: naviguer  Espace: toggle ",
                app.focus == Focus::Caps,
            )),
        caps_row[0],
    );

    f.render_widget(
        Paragraph::new(custom_caps_widget(app))
            .block(focused_block(
                " Custom — Entree: ajouter  Suppr: retirer ",
                app.focus == Focus::CustomCap,
            )),
        caps_row[1],
    );

    f.render_widget(
        Paragraph::new(peers_widget(app))
            .block(focused_block(
                " Peers — Entree: ajouter  Suppr: retirer le dernier ",
                app.focus == Focus::Peers,
            )),
        chunks[3],
    );

    f.render_widget(
        Paragraph::new(format!(" {}{}", app.recipes, cursor(app.focus == Focus::Recipes)))
            .block(focused_block(" Fichier recettes (optionnel) ", app.focus == Focus::Recipes)),
        chunks[4],
    );

    f.render_widget(
        Paragraph::new("  Tab: champ suivant   F5 / Entree (sur Host ou Recettes): demarrer   Echap: quitter")
            .style(Style::default().fg(Color::DarkGray)),
        chunks[5],
    );
}

fn caps_grid(app: &App) -> Vec<Line<'static>> {
    let mut lines = vec![];
    let mut i = 0;
    while i < CAPS.len() {
        let mut spans = vec![Span::raw("  ")];
        for col in 0..CAP_COLS {
            let idx = i + col;
            if idx >= CAPS.len() { break; }
            let checked = if app.caps[idx] { "x" } else { " " };
            let cell = format!("[{checked}] {:<15}", CAPS[idx]);
            let style = if idx == app.cap_idx && app.focus == Focus::Caps {
                Style::default().bg(Color::Cyan).fg(Color::Black)
            } else if app.caps[idx] {
                Style::default().fg(Color::Green)
            } else {
                Style::default()
            };
            spans.push(Span::styled(cell, style));
        }
        lines.push(Line::from(spans));
        i += CAP_COLS;
    }
    lines
}

fn custom_caps_widget(app: &App) -> Vec<Line<'static>> {
    let mut lines: Vec<Line> = app.custom_caps.iter()
        .map(|c| Line::from(Span::styled(format!(" {c}"), Style::default().fg(Color::Magenta))))
        .collect();
    lines.push(Line::from(format!(" > {}{}", app.custom_buf, cursor(app.focus == Focus::CustomCap))));
    lines
}

fn peers_widget(app: &App) -> Vec<Line<'static>> {
    let mut lines: Vec<Line> = app.peers.iter()
        .map(|p| Line::from(format!("  • {p}")))
        .collect();
    lines.push(Line::from(format!("  > {}{}", app.peer_buf, cursor(app.focus == Focus::Peers))));
    lines
}
