#[path = "tui/tui.rs"]
pub mod tui;

#[path = "ui/ui.rs"]
pub mod ui;

pub fn run_tui() -> Result<(), Box<dyn std::error::Error>> {
    tui::run().map_err(|e| Box::new(e) as Box<dyn std::error::Error>)
}

#[allow(dead_code)]
pub fn run_ui() -> Result<(), Box<dyn std::error::Error>> {
    ui::run().map_err(|e| Box::new(e) as Box<dyn std::error::Error>)
}

