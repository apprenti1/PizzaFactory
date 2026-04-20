//! Charge `config.toml` une seule fois au démarrage.
//! Donne accès aux capabilities reconnues et aux params par défaut des steps.

use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

static CONFIG: OnceLock<Config> = OnceLock::new();

/// Retourne la config chargée (lecture du TOML embarqué à la compilation).
pub fn get() -> &'static Config {
    CONFIG.get_or_init(|| {
        toml::from_str(include_str!("../config.toml"))
            .expect("config.toml invalide")
    })
}

#[derive(Deserialize)]
pub struct Config {
    pub capabilities:  Capabilities,
    /// step name → { param_name → param_value }
    pub step_defaults: HashMap<String, HashMap<String, String>>,
}

#[derive(Deserialize)]
pub struct Capabilities {
    pub list: Vec<String>,
}
