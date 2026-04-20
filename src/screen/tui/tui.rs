use std::io;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ratatui::{
    backend::CrosstermBackend,
    crossterm::{
        event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind},
        execute,
        terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
    },
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, Paragraph},
    Frame, Terminal,
};

use tokio::runtime::Handle;
use crate::network::node::{NodeState, Shared};

const CAPS: &[&str] = &[
    "MakeDough", "AddBase", "AddOliveOil", "AddGarlic", "AddCheese",
    "AddPepperoni", "AddMushrooms", "AddHam", "AddOnion", "AddBellPepper",
    "AddChiliFlakes", "AddBBQSauce", "AddPineapple", "AddChicken", "AddBasil",
    "AddOregano", "Bake",
];
const CAP_COLS: usize = 3;

// ─── Screens / Focus ──────────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq)]
enum Screen { Menu, Setup, Running, Client }

#[derive(Clone, Copy, PartialEq)]
enum Focus { Host, Caps, CustomCap, Peers, Recipes }

#[derive(Clone, Copy, PartialEq)]
enum ClientFocus { Peer, Action, Result }

#[derive(Clone, Copy, PartialEq)]
enum ClientAction { ListRecipes, GetRecipe, Order }

impl ClientAction {
    const ALL: &'static [ClientAction] = &[
        ClientAction::ListRecipes,
        ClientAction::GetRecipe,
        ClientAction::Order,
    ];
    fn label(self) -> &'static str {
        match self {
            ClientAction::ListRecipes => "list-recipes",
            ClientAction::GetRecipe   => "get-recipe",
            ClientAction::Order       => "order",
        }
    }
    fn needs_arg(self) -> bool {
        !matches!(self, ClientAction::ListRecipes)
    }
    fn arg_hint(self) -> &'static str {
        match self {
            ClientAction::GetRecipe => "nom de la recette",
            ClientAction::Order     => "nom de la recette",
            _                       => "",
        }
    }
}

// ─── App state ────────────────────────────────────────────────────────────────

struct App {
    screen:   Screen,
    quit:     bool,
    menu_idx: usize,  // 0 = noeud, 1 = client

    // Setup node
    host:        String,
    caps:        [bool; 17],
    cap_idx:     usize,
    custom_caps: Vec<String>,
    custom_buf:  String,
    focus:       Focus,
    peers:       Vec<String>,
    peer_buf:    String,
    recipes:     String,

    // Running node
    node:     Option<Shared>,
    logs:     Vec<String>,

    // Client
    c_focus:   ClientFocus,
    c_peer:    String,
    c_action:  usize,   // index dans ClientAction::ALL
    c_arg:     String,
    c_running: bool,
    c_scroll:  usize,   // lignes remontées depuis le bas dans le panneau résultat
    // résultats partagés entre la tâche async et le render
    c_result:  Arc<std::sync::Mutex<Vec<String>>>,
}

impl App {
    fn new() -> Self {
        Self {
            screen:   Screen::Menu,
            quit:     false,
            menu_idx: 0,
            host:        "127.0.0.1:9001".into(),
            caps:        [false; 17],
            cap_idx:     0,
            custom_caps: vec![],
            custom_buf:  String::new(),
            focus:       Focus::Host,
            peers:       vec![],
            peer_buf:    String::new(),
            recipes:     String::new(),
            node:     None,
            logs:     vec![],
            c_focus:   ClientFocus::Peer,
            c_peer:    String::new(),
            c_action:  0,
            c_arg:     String::new(),
            c_running: false,
            c_scroll:  0,
            c_result:  Arc::new(std::sync::Mutex::new(vec![])),
        }
    }

    fn selected_caps(&self) -> Vec<String> {
        let mut v: Vec<String> = CAPS.iter().enumerate()
            .filter(|(i, _)| self.caps[*i])
            .map(|(_, c)| c.to_string())
            .collect();
        v.extend(self.custom_caps.iter().cloned());
        v
    }

    fn log(&mut self, msg: impl Into<String>) {
        use std::time::{SystemTime, UNIX_EPOCH};
        let s = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        self.logs.push(format!("[{:02}:{:02}:{:02}] {}", s/3600%24, s/60%60, s%60, msg.into()));
        if self.logs.len() > 200 { self.logs.remove(0); }
    }
}

// ─── Entry point ─────────────────────────────────────────────────────────────

pub fn run() -> io::Result<()> {
    // block_in_place permet au runtime tokio de continuer à scheduler
    // les tâches async (node, gossip…) pendant que le TUI tourne en bloquant
    tokio::task::block_in_place(|| {
        enable_raw_mode()?;
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
        let mut terminal = Terminal::new(CrosstermBackend::new(stdout))?;

        let res = event_loop(&mut terminal);

        disable_raw_mode()?;
        execute!(terminal.backend_mut(), LeaveAlternateScreen, DisableMouseCapture)?;
        terminal.show_cursor()?;
        res
    })
}

fn event_loop(terminal: &mut Terminal<CrosstermBackend<io::Stdout>>) -> io::Result<()> {
    let mut app = App::new();
    loop {
        terminal.draw(|f| draw(&app, f))?;
        if event::poll(Duration::from_millis(100))? {
            if let Event::Key(k) = event::read()? {
                if k.kind == KeyEventKind::Press {
                    on_key(&mut app, k.code);
                }
            }
        }
        if app.quit { return Ok(()); }
    }
}

// ─── Input ───────────────────────────────────────────────────────────────────

fn on_key(app: &mut App, key: KeyCode) {
    match app.screen {
        Screen::Menu    => on_menu(app, key),
        Screen::Setup   => on_setup(app, key),
        Screen::Running => on_running(app, key),
        Screen::Client  => on_client(app, key),
    }
}

fn on_menu(app: &mut App, key: KeyCode) {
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

fn on_setup(app: &mut App, key: KeyCode) {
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

        // Navigation caps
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

        // Peer input
        KeyCode::Enter if app.focus == Focus::Peers => {
            let s = app.peer_buf.trim().to_string();
            if !s.is_empty() && !app.peers.contains(&s) {
                app.peers.push(s);
            }
            app.peer_buf.clear();
        }
        KeyCode::Delete if app.focus == Focus::Peers => {
            if app.peer_buf.is_empty() { app.peers.pop(); }
            else { app.peer_buf.pop(); }
        }

        // Custom cap : Entrée pour ajouter, Suppr pour retirer le dernier
        KeyCode::Enter if app.focus == Focus::CustomCap => {
            let s = app.custom_buf.trim().to_string();
            if !s.is_empty() && !app.custom_caps.contains(&s) {
                app.custom_caps.push(s);
            }
            app.custom_buf.clear();
        }
        KeyCode::Delete if app.focus == Focus::CustomCap => {
            if app.custom_buf.is_empty() { app.custom_caps.pop(); }
            else { app.custom_buf.pop(); }
        }

        // Start
        KeyCode::F(5) => launch(app),
        KeyCode::Enter if app.focus == Focus::Host    => launch(app),
        KeyCode::Enter if app.focus == Focus::Recipes => launch(app),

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

fn on_running(app: &mut App, key: KeyCode) {
    if matches!(key, KeyCode::Char('q') | KeyCode::Esc) {
        app.quit = true;
    }
}

fn on_client(app: &mut App, key: KeyCode) {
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
        KeyCode::PageDown if app.c_focus == ClientFocus::Result => { app.c_scroll = app.c_scroll.saturating_sub(10); }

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
    let action = ClientAction::ALL[app.c_action];
    let peer_str = app.c_peer.trim().to_string();
    let arg = app.c_arg.trim().to_string();

    let peer: std::net::SocketAddr = match peer_str.parse() {
        Ok(a) => a,
        Err(_) => {
            *app.c_result.lock().unwrap() = vec![format!("Adresse invalide: {peer_str}")];
            return;
        }
    };
    if action.needs_arg() && arg.is_empty() { return; }

    // Vider et marquer "en cours"
    *app.c_result.lock().unwrap() = vec!["(en cours...)".into()];
    app.c_running = true;
    app.c_scroll = 0;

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

// ─── Client helpers (retournent Vec<String> au lieu de println!) ──────────────

async fn client_list_recipes(peer: std::net::SocketAddr) -> Vec<String> {
    use crate::network::{cbor::{as_map, as_str, get_key}, framing::{send_frame, recv_frame}, messages::msg_list_recipes};
    use tokio::net::TcpStream;
    use crate::network::cbor::parse_addr;

    let Ok((host, port)) = parse_addr(&peer.to_string()) else { return vec!["parse error".into()]; };
    let Ok(mut s) = TcpStream::connect((host.as_str(), port)).await else { return vec!["connexion echouee".into()]; };
    if send_frame(&mut s, &msg_list_recipes()).await.is_err() { return vec!["envoi echoue".into()]; }
    let Ok(resp) = recv_frame(&mut s).await else { return vec!["pas de reponse".into()]; };

    let mut out = vec!["Recettes disponibles:".into()];
    let pairs = as_map(&resp).and_then(|p| get_key(p, "recipe_list_answer")).and_then(as_map)
        .and_then(|p| get_key(p, "recipes")).and_then(as_map);
    let Some(recipe_pairs) = pairs else { return vec!["format invalide".into()]; };

    let mut names: Vec<&str> = recipe_pairs.iter().filter_map(|(k, _)| as_str(k)).collect();
    names.sort();
    for name in names {
        out.push(format!("  {name}"));
    }
    out
}

async fn client_get_recipe(peer: std::net::SocketAddr, name: String) -> Vec<String> {
    use crate::network::{cbor::{as_map, as_str, get_key}, framing::{send_frame, recv_frame}, messages::msg_get_recipe};
    use tokio::net::TcpStream;
    use crate::network::cbor::parse_addr;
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
    use crate::network::{cbor::{as_map, as_str, get_key}, framing::{send_frame, recv_frame}, messages::msg_order};
    use tokio::net::TcpStream;
    use crate::network::cbor::parse_addr;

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

// ─── Launch node ─────────────────────────────────────────────────────────────

fn launch(app: &mut App) {
    use crate::network::node::parse_recipes;
    use crate::network::cbor::parse_addr;
    use crate::core::start_node_with_state;
    use crate::cli::StartArgs;

    let caps = app.selected_caps();
    if caps.is_empty() {
        app.log("Selectionne au moins une capability");
        return;
    }

    let host: std::net::SocketAddr = match app.host.trim().parse() {
        Ok(a) => a,
        Err(_) => { app.log(format!("Host invalide: {}", app.host)); return; }
    };

    let peers: Vec<std::net::SocketAddr> = app.peers.iter()
        .filter_map(|p| p.parse().ok())
        .collect();

    let recipes_path = app.recipes.trim().to_string();
    let recipes_file = if recipes_path.is_empty() { None }
                       else { Some(std::path::PathBuf::from(&recipes_path)) };

    // Construire le NodeState depuis le formulaire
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

    // Enregistrer les peers dans le state
    {
        let state2 = state.clone();
        let peer_strs: Vec<String> = peers.iter().map(|p| p.to_string()).collect();
        Handle::current().spawn(async move {
            let mut s = state2.write().await;
            for addr in peer_strs {
                s.peers.entry(addr).or_default();
            }
        });
    }

    // Garder le clone pour l'affichage TUI
    app.node = Some(state.clone());
    app.screen = Screen::Running;
    app.log(format!("Node demarre sur {host}"));
    let caps_log: Vec<String> = caps.clone();
    let peers_log: Vec<String> = app.peers.clone();
    for c in &caps_log  { app.log(format!("  cap: {c}")); }
    for p in &peers_log { app.log(format!("  peer: {p}")); }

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

    // Lancer le node avec le state déjà construit
    Handle::current().spawn(async move {
        if let Err(e) = start_node_with_state(args, state).await {
            eprintln!("Node error: {e}");
        }
    });
}

// ─── Render ───────────────────────────────────────────────────────────────────

fn draw(app: &App, f: &mut Frame) {
    match app.screen {
        Screen::Menu    => draw_menu(app, f),
        Screen::Setup   => draw_setup(app, f),
        Screen::Running => draw_running(app, f),
        Screen::Client  => draw_client(app, f),
    }
}

// ─── Menu screen ─────────────────────────────────────────────────────────────

fn draw_menu(app: &App, f: &mut Frame) {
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
    let box_area = horiz[1];

    let items: Vec<ListItem> = [
        ("Demarrer un noeud",   "Configure et lance un noeud du reseau"),
        ("Mode client",         "Envoie des commandes a un noeud existant"),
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
        box_area,
    );
}

// ─── Client screen ───────────────────────────────────────────────────────────

fn draw_client(app: &App, f: &mut Frame) {
    let area = f.area();
    let chunks = Layout::vertical([
        Constraint::Length(3),  // header
        Constraint::Length(3),  // peer
        Constraint::Length(7),  // actions
        Constraint::Fill(1),    // résultats
        Constraint::Length(2),  // aide
    ]).split(area);

    f.render_widget(
        Paragraph::new(" Pizza Factory — Mode client")
            .style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))
            .block(Block::default().borders(Borders::ALL)),
        chunks[0],
    );

    // Champ peer
    f.render_widget(
        Paragraph::new(format!(" {}{}", app.c_peer, cursor(app.c_focus == ClientFocus::Peer)))
            .block(focused_block(" Peer (adresse:port) ", app.c_focus == ClientFocus::Peer)),
        chunks[1],
    );

    // Liste des actions + champ arg si besoin
    let _action = ClientAction::ALL[app.c_action];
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
        List::new(action_items)
            .block(focused_block(
                " Action — haut/bas: choisir  Tab: changer champ  Entree: executer ",
                app.c_focus == ClientFocus::Action,
            )),
        chunks[2],
    );

    // Résultats — on clone pour libérer le lock avant le render
    let result_lines: Vec<String> = app.c_result.lock().unwrap().clone();
    let h = chunks[3].height.saturating_sub(2) as usize;
    let total = result_lines.len();
    // c_scroll = lignes remontées depuis le bas ; on clamp pour ne pas dépasser le haut
    let max_scroll = total.saturating_sub(h);
    let scroll = app.c_scroll.min(max_scroll);
    let start = total.saturating_sub(h + scroll);
    let items: Vec<ListItem> = result_lines[start..start + h.min(total.saturating_sub(start))]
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

// ─── Setup screen ─────────────────────────────────────────────────────────────

fn draw_setup(app: &App, f: &mut Frame) {
    let area = f.area();
    let chunks = Layout::vertical([
        Constraint::Length(3),  // header
        Constraint::Length(3),  // host
        Constraint::Length(8),  // caps (grille + custom côte à côte)
        Constraint::Length(5),  // peers
        Constraint::Length(3),  // recipes
        Constraint::Length(2),  // aide
        Constraint::Fill(1),
    ]).split(area);

    f.render_widget(
        Paragraph::new(" Pizza Factory — Configuration du noeud")
            .style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))
            .block(Block::default().borders(Borders::ALL)),
        chunks[0],
    );

    // Host
    f.render_widget(
        Paragraph::new(format!(" {}{}", app.host, cursor(app.focus == Focus::Host)))
            .block(focused_block(" Host ", app.focus == Focus::Host)),
        chunks[1],
    );

    // Capabilities : grille (2/3) | custom (1/3) côte à côte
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

    // Peers
    f.render_widget(
        Paragraph::new(peers_widget(app))
            .block(focused_block(
                " Peers — Entree: ajouter  Suppr: retirer le dernier ",
                app.focus == Focus::Peers,
            )),
        chunks[3],
    );

    // Recipes file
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

fn focused_block(title: &str, active: bool) -> Block<'_> {
    let style = if active { Style::default().fg(Color::Cyan) } else { Style::default() };
    Block::default().title(title).borders(Borders::ALL).border_style(style)
}

fn cursor(active: bool) -> &'static str {
    if active { "_" } else { "" }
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
        .map(|c| Line::from(Span::styled(
            format!(" {c}"),
            Style::default().fg(Color::Magenta),
        )))
        .collect();
    lines.push(Line::from(format!(
        " > {}{}",
        app.custom_buf,
        cursor(app.focus == Focus::CustomCap),
    )));
    lines
}

fn peers_widget(app: &App) -> Vec<Line<'static>> {
    let mut lines: Vec<Line> = app.peers.iter()
        .map(|p| Line::from(format!("  • {p}")))
        .collect();
    lines.push(Line::from(format!(
        "  > {}{}",
        app.peer_buf,
        cursor(app.focus == Focus::Peers),
    )));
    lines
}

// ─── Running screen ───────────────────────────────────────────────────────────

fn draw_running(app: &App, f: &mut Frame) {
    let area = f.area();
    let chunks = Layout::vertical([
        Constraint::Length(3),
        Constraint::Fill(1),
        Constraint::Length(2),
    ]).split(area);

    // Header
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

    // Body : reseau | recettes | logs
    let body = Layout::horizontal([
        Constraint::Percentage(38),
        Constraint::Percentage(32),
        Constraint::Percentage(30),
    ]).split(chunks[1]);

    draw_network(app, f, body[0]);
    draw_recipes(app, f, body[1]);
    draw_logs(app, f, body[2]);

    f.render_widget(
        Paragraph::new("  q / Echap: quitter")
            .style(Style::default().fg(Color::DarkGray)),
        chunks[2],
    );
}

fn draw_network(app: &App, f: &mut Frame, area: Rect) {
    let Ok(s) = app.node.as_ref().and_then(|n| n.try_read().ok()).ok_or(()) else {
        f.render_widget(
            Block::default().title(" Reseau ").borders(Borders::ALL),
            area,
        );
        return;
    };

    let now    = Instant::now();
    let dead_after = Duration::from_secs(10);
    let mut items: Vec<ListItem> = vec![];

    // Noeud local
    items.push(ListItem::new(Line::from(vec![
        Span::styled("  ", Style::default()),
        Span::styled("* ", Style::default().fg(Color::Green)),
        Span::styled(
            format!("{} (local)", s.addr),
            Style::default().add_modifier(Modifier::BOLD),
        ),
    ])));
    if !s.capabilities.is_empty() {
        items.push(ListItem::new(
            Span::styled(format!("    caps:    {}", s.capabilities.join(", ")), Style::default().fg(Color::Green))
        ));
    }
    items.push(ListItem::new(""));

    // Peers triés par adresse
    let mut peers: Vec<(&String, _)> = s.peers.iter().collect();
    peers.sort_by_key(|(a, _)| a.as_str());

    for (addr, info) in &peers {
        let (alive, age) = match info.last_seen {
            None    => (false, "jamais vu".to_string()),
            Some(t) => {
                let d = now.duration_since(t);
                let alive = d < dead_after;
                let txt = if d.as_secs() > 0 {
                    format!("{:.1}s", d.as_secs_f64())
                } else {
                    format!("{}ms", d.as_millis())
                };
                (alive, txt)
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
        let is_remix = name.contains(" remix");
        let name_style = if is_remix {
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

    let count = s.recipes.len();
    let title = format!(" Recettes ({count}) ");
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
