use std::io;
use std::sync::Arc;
use std::time::Duration;

use ratatui::{
    backend::CrosstermBackend,
    crossterm::{
        event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind},
        execute,
        terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
    },
    style::{Color, Style},
    widgets::{Block, Borders},
    Frame, Terminal,
};

use crate::network::node::Shared;

#[path = "menu.rs"]    mod menu;
#[path = "setup.rs"]   mod setup;
#[path = "running.rs"] mod running;
#[path = "client.rs"]  mod client;

// ─── Shared constants ─────────────────────────────────────────────────────────

pub const CAPS: &[&str] = &[
    "MakeDough", "AddBase", "AddOliveOil", "AddGarlic", "AddCheese",
    "AddPepperoni", "AddMushrooms", "AddHam", "AddOnion", "AddBellPepper",
    "AddChiliFlakes", "AddBBQSauce", "AddPineapple", "AddChicken", "AddBasil",
    "AddOregano", "Bake",
];
pub const CAP_COLS: usize = 3;

// ─── Shared types ─────────────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq)]
pub enum Screen { Menu, Setup, Running, Client }

#[derive(Clone, Copy, PartialEq)]
pub enum Focus { Host, Caps, CustomCap, Peers, Recipes }

#[derive(Clone, Copy, PartialEq)]
pub enum ClientFocus { Peer, Action, Result }

#[derive(Clone, Copy, PartialEq)]
pub enum ClientAction { ListRecipes, GetRecipe, Order }

impl ClientAction {
    pub const ALL: &'static [ClientAction] = &[
        ClientAction::ListRecipes,
        ClientAction::GetRecipe,
        ClientAction::Order,
    ];
    pub fn label(self) -> &'static str {
        match self {
            ClientAction::ListRecipes => "list-recipes",
            ClientAction::GetRecipe   => "get-recipe",
            ClientAction::Order       => "order",
        }
    }
    pub fn needs_arg(self) -> bool {
        !matches!(self, ClientAction::ListRecipes)
    }
    pub fn arg_hint(self) -> &'static str {
        match self {
            ClientAction::GetRecipe => "nom de la recette",
            ClientAction::Order     => "nom de la recette",
            _                       => "",
        }
    }
}

// ─── App state ────────────────────────────────────────────────────────────────

pub struct App {
    pub screen:   Screen,
    pub quit:     bool,
    pub menu_idx: usize,

    pub host:        String,
    pub caps:        [bool; 17],
    pub cap_idx:     usize,
    pub custom_caps: Vec<String>,
    pub custom_buf:  String,
    pub focus:       Focus,
    pub peers:       Vec<String>,
    pub peer_buf:    String,
    pub recipes:     String,

    pub node: Option<Shared>,
    pub logs: Vec<String>,

    pub c_focus:   ClientFocus,
    pub c_peer:    String,
    pub c_action:  usize,
    pub c_arg:     String,
    pub c_running: bool,
    pub c_scroll:  usize,
    pub c_result:  Arc<std::sync::Mutex<Vec<String>>>,
}

impl App {
    pub fn new() -> Self {
        Self {
            screen:      Screen::Menu,
            quit:        false,
            menu_idx:    0,
            host:        "127.0.0.1:9001".into(),
            caps:        [false; 17],
            cap_idx:     0,
            custom_caps: vec![],
            custom_buf:  String::new(),
            focus:       Focus::Host,
            peers:       vec![],
            peer_buf:    String::new(),
            recipes:     String::new(),
            node:        None,
            logs:        vec![],
            c_focus:     ClientFocus::Peer,
            c_peer:      String::new(),
            c_action:    0,
            c_arg:       String::new(),
            c_running:   false,
            c_scroll:    0,
            c_result:    Arc::new(std::sync::Mutex::new(vec![])),
        }
    }

    pub fn selected_caps(&self) -> Vec<String> {
        let mut v: Vec<String> = CAPS.iter().enumerate()
            .filter(|(i, _)| self.caps[*i])
            .map(|(_, c)| c.to_string())
            .collect();
        v.extend(self.custom_caps.iter().cloned());
        v
    }

    pub fn log(&mut self, msg: impl Into<String>) {
        use std::time::{SystemTime, UNIX_EPOCH};
        let s = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        self.logs.push(format!("[{:02}:{:02}:{:02}] {}", s/3600%24, s/60%60, s%60, msg.into()));
        if self.logs.len() > 200 { self.logs.remove(0); }
    }
}

// ─── Shared helpers ───────────────────────────────────────────────────────────

pub fn focused_block(title: &str, active: bool) -> Block<'_> {
    let style = if active { Style::default().fg(Color::Cyan) } else { Style::default() };
    Block::default().title(title).borders(Borders::ALL).border_style(style)
}

pub fn cursor(active: bool) -> &'static str {
    if active { "_" } else { "" }
}

// ─── Entry point ─────────────────────────────────────────────────────────────

pub fn run() -> io::Result<()> {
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

fn on_key(app: &mut App, key: KeyCode) {
    match app.screen {
        Screen::Menu    => menu::on_menu(app, key),
        Screen::Setup   => setup::on_setup(app, key),
        Screen::Running => running::on_running(app, key),
        Screen::Client  => client::on_client(app, key),
    }
}

fn draw(app: &App, f: &mut Frame) {
    match app.screen {
        Screen::Menu    => menu::draw_menu(app, f),
        Screen::Setup   => setup::draw_setup(app, f),
        Screen::Running => running::draw_running(app, f),
        Screen::Client  => client::draw_client(app, f),
    }
}
