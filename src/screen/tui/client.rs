use ratatui::{
    crossterm::event::KeyCode,
    layout::{Constraint, Layout},
    style::{Color, Modifier, Style},
    text::Span,
    widgets::{Block, Borders, List, ListItem, Paragraph},
    Frame,
};

use tokio::runtime::Handle;

use super::{App, ClientAction, ClientFocus, Screen, cursor, focused_block};

pub fn on_client(app: &mut App, key: KeyCode) {
    if app.c_running { return; }
    match key {
        KeyCode::Esc => app.screen = Screen::Menu,

        KeyCode::Tab => app.c_focus = match app.c_focus {
            ClientFocus::Peer   => ClientFocus::Action,
            ClientFocus::Action => ClientFocus::Result,
            ClientFocus::Result => ClientFocus::Peer,
        },
        KeyCode::BackTab => app.c_focus = match app.c_focus {
            ClientFocus::Peer   => ClientFocus::Result,
            ClientFocus::Action => ClientFocus::Peer,
            ClientFocus::Result => ClientFocus::Action,
        },

        KeyCode::Up => match app.c_focus {
            ClientFocus::Action => {
                if app.c_action > 0 { app.c_action -= 1; app.c_arg.clear(); }
            }
            ClientFocus::Result => { app.c_scroll += 1; }
            _ => {}
        },
        KeyCode::Down => match app.c_focus {
            ClientFocus::Action => {
                if app.c_action + 1 < ClientAction::ALL.len() { app.c_action += 1; app.c_arg.clear(); }
            }
            ClientFocus::Result => { app.c_scroll = app.c_scroll.saturating_sub(1); }
            _ => {}
        },
        KeyCode::PageUp   if app.c_focus == ClientFocus::Result => { app.c_scroll += 10; }
        KeyCode::PageDown if app.c_focus == ClientFocus::Result => {
            app.c_scroll = app.c_scroll.saturating_sub(10);
        }

        KeyCode::Enter => run_client_action(app),

        KeyCode::Backspace => match app.c_focus {
            ClientFocus::Peer   => { app.c_peer.pop(); }
            ClientFocus::Action => { app.c_arg.pop(); }
            ClientFocus::Result => {}
        },
        KeyCode::Char(c) => match app.c_focus {
            ClientFocus::Peer   => app.c_peer.push(c),
            ClientFocus::Action => app.c_arg.push(c),
            ClientFocus::Result => {}
        },
        _ => {}
    }
}

fn run_client_action(app: &mut App) {
    let action   = ClientAction::ALL[app.c_action];
    let peer_str = app.c_peer.trim().to_string();
    let arg      = app.c_arg.trim().to_string();

    let peer: std::net::SocketAddr = match peer_str.parse() {
        Ok(a) => a,
        Err(_) => {
            *app.c_result.lock().unwrap() = vec![format!("Adresse invalide: {peer_str}")];
            return;
        }
    };
    if action.needs_arg() && arg.is_empty() { return; }

    *app.c_result.lock().unwrap() = vec!["(en cours...)".into()];
    app.c_running = true;
    app.c_scroll  = 0;

    let buf = app.c_result.clone();
    Handle::current().spawn(async move {
        let lines = match action {
            ClientAction::ListRecipes => client_list_recipes(peer).await,
            ClientAction::GetRecipe   => client_get_recipe(peer, arg).await,
            ClientAction::Order       => client_order(peer, arg).await,
        };
        *buf.lock().unwrap() = lines;
    });

    app.c_running = false;
}

async fn client_list_recipes(peer: std::net::SocketAddr) -> Vec<String> {
    use crate::network::{
        cbor::{as_map, as_str, get_key, parse_addr},
        framing::{send_frame, recv_frame},
        messages::msg_list_recipes,
    };
    use tokio::net::TcpStream;

    let Ok((host, port)) = parse_addr(&peer.to_string()) else { return vec!["parse error".into()]; };
    let Ok(mut s) = TcpStream::connect((host.as_str(), port)).await else { return vec!["connexion echouee".into()]; };
    if send_frame(&mut s, &msg_list_recipes()).await.is_err() { return vec!["envoi echoue".into()]; }
    let Ok(resp) = recv_frame(&mut s).await else { return vec!["pas de reponse".into()]; };

    let pairs = as_map(&resp)
        .and_then(|p| get_key(p, "recipe_list_answer"))
        .and_then(as_map)
        .and_then(|p| get_key(p, "recipes"))
        .and_then(as_map);
    let Some(recipe_pairs) = pairs else { return vec!["format invalide".into()]; };

    let mut out = vec!["Recettes disponibles:".into()];
    let mut names: Vec<&str> = recipe_pairs.iter().filter_map(|(k, _)| as_str(k)).collect();
    names.sort();
    for name in names { out.push(format!("  {name}")); }
    out
}

async fn client_get_recipe(peer: std::net::SocketAddr, name: String) -> Vec<String> {
    use crate::network::{
        cbor::{as_map, as_str, get_key, parse_addr},
        framing::{send_frame, recv_frame},
        messages::msg_get_recipe,
    };
    use tokio::net::TcpStream;
    use ciborium::value::Value;

    let Ok((host, port)) = parse_addr(&peer.to_string()) else { return vec!["parse error".into()]; };
    let Ok(mut s) = TcpStream::connect((host.as_str(), port)).await else { return vec!["connexion echouee".into()]; };
    if send_frame(&mut s, &msg_get_recipe(&name)).await.is_err() { return vec!["envoi echoue".into()]; }
    let Ok(resp) = recv_frame(&mut s).await else { return vec!["pas de reponse".into()]; };

    let ans = as_map(&resp).and_then(|p| get_key(p, "recipe_answer")).and_then(as_map);
    let Some(ans) = ans else { return vec!["format invalide".into()]; };
    match get_key(ans, "recipe") {
        Some(Value::Null) | None => vec![format!("{name}: introuvable")],
        Some(v) => vec![
            format!("{name} trouve:"),
            format!("  {}", as_str(v).unwrap_or("")),
        ],
    }
}

async fn client_order(peer: std::net::SocketAddr, recipe: String) -> Vec<String> {
    use crate::network::{
        cbor::{as_map, as_str, get_key, parse_addr},
        framing::{send_frame, recv_frame},
        messages::msg_order,
    };
    use tokio::net::TcpStream;

    let Ok((host, port)) = parse_addr(&peer.to_string()) else { return vec!["parse error".into()]; };
    let Ok(mut s) = TcpStream::connect((host.as_str(), port)).await else { return vec!["connexion echouee".into()]; };
    if send_frame(&mut s, &msg_order(&recipe)).await.is_err() { return vec!["envoi echoue".into()]; }

    let mut out = vec![];
    loop {
        let Ok(msg) = recv_frame(&mut s).await else { break };
        let Some(pairs) = as_map(&msg) else { break };
        if let Some(v) = get_key(pairs, "order_receipt") {
            let oid = as_map(v).and_then(|p| get_key(p, "order_id")).and_then(as_str).unwrap_or("?");
            out.push(format!("Receipt: {oid}"));
        } else if let Some(v) = get_key(pairs, "order_declined") {
            let r = as_map(v).and_then(|p| get_key(p, "message")).and_then(as_str).unwrap_or("?");
            out.push(format!("Decline: {r}"));
            break;
        } else if let Some(v) = get_key(pairs, "completed_order") {
            let res = as_map(v).and_then(|p| get_key(p, "result")).and_then(as_str).unwrap_or("{}");
            out.push(format!("Commande '{recipe}' completee:"));
            match serde_json::from_str::<serde_json::Value>(res) {
                Ok(j) => for line in serde_json::to_string_pretty(&j).unwrap_or_default().lines() {
                    out.push(format!("  {line}"));
                },
                Err(_) => out.push(format!("  {res}")),
            }
            break;
        } else { break; }
    }
    out
}

pub fn draw_client(app: &App, f: &mut Frame) {
    let area = f.area();
    let chunks = Layout::vertical([
        Constraint::Length(3),
        Constraint::Length(3),
        Constraint::Length(7),
        Constraint::Fill(1),
        Constraint::Length(2),
    ]).split(area);

    f.render_widget(
        Paragraph::new(" Pizza Factory — Mode client")
            .style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))
            .block(Block::default().borders(Borders::ALL)),
        chunks[0],
    );

    f.render_widget(
        Paragraph::new(format!(" {}{}", app.c_peer, cursor(app.c_focus == ClientFocus::Peer)))
            .block(focused_block(" Peer (adresse:port) ", app.c_focus == ClientFocus::Peer)),
        chunks[1],
    );

    let action_items: Vec<ListItem> = ClientAction::ALL.iter().enumerate().map(|(i, a)| {
        let selected = i == app.c_action;
        let style = if selected && app.c_focus == ClientFocus::Action {
            Style::default().bg(Color::Cyan).fg(Color::Black)
        } else if selected {
            Style::default().fg(Color::Cyan)
        } else {
            Style::default()
        };
        let marker = if selected { "> " } else { "  " };
        let arg_part = if selected && a.needs_arg() {
            format!("  [{}{}]", app.c_arg, cursor(app.c_focus == ClientFocus::Action))
        } else if a.needs_arg() {
            format!("  <{}>", a.arg_hint())
        } else {
            String::new()
        };
        ListItem::new(Span::styled(format!("{marker}{}{arg_part}", a.label()), style))
    }).collect();

    f.render_widget(
        List::new(action_items).block(focused_block(
            " Action — haut/bas: choisir  Tab: changer champ  Entree: executer ",
            app.c_focus == ClientFocus::Action,
        )),
        chunks[2],
    );

    let result_lines: Vec<String> = app.c_result.lock().unwrap().clone();
    let h         = chunks[3].height.saturating_sub(2) as usize;
    let total     = result_lines.len();
    let max_scroll = total.saturating_sub(h);
    let scroll    = app.c_scroll.min(max_scroll);
    let start     = total.saturating_sub(h + scroll);
    let visible   = h.min(total.saturating_sub(start));
    let items: Vec<ListItem> = result_lines[start..start + visible]
        .iter()
        .map(|l| ListItem::new(l.as_str()))
        .collect();

    let result_focused = app.c_focus == ClientFocus::Result;
    let scroll_hint = if max_scroll > 0 {
        format!(" Resultat  [{}/{}] ", total.saturating_sub(start), total)
    } else {
        " Resultat ".to_string()
    };
    f.render_widget(
        List::new(items)
            .block(focused_block(&scroll_hint, result_focused))
            .style(Style::default().fg(Color::Gray)),
        chunks[3],
    );

    let help = if result_focused {
        "  Tab: changer champ   Haut/Bas / PgUp/PgDn: scroller   Echap: menu"
    } else {
        "  Tab: changer champ   Entree: executer   Echap: menu"
    };
    f.render_widget(
        Paragraph::new(help).style(Style::default().fg(Color::DarkGray)),
        chunks[4],
    );
}
