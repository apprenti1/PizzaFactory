//! Constructeurs de messages du protocole Pizza Factory.

use ciborium::value::Value;
use crate::cmap;
use crate::network::cbor::{text, uuid_tag, addr_tag, cbor_null, cbor_int, now_micros};

// ─── Messages client → noeud ───────────────────────────────────────────────────

pub fn msg_list_recipes() -> Value { text("list_recipes") }

pub fn msg_get_recipe(name: &str) -> Value {
    cmap!("get_recipe" => cmap!("recipe_name" => text(name)))
}

pub fn msg_order(name: &str) -> Value {
    cmap!("order" => cmap!("recipe_name" => text(name)))
}

// ─── Messages noeud → client ───────────────────────────────────────────────────

pub fn msg_order_receipt(oid: &str) -> Value {
    cmap!("order_receipt" => cmap!("order_id" => uuid_tag(oid)))
}

pub fn msg_order_declined(reason: &str) -> Value {
    cmap!("order_declined" => cmap!("message" => text(reason)))
}

pub fn msg_completed_order(recipe: &str, result_json: &str) -> Value {
    // Note: result est une string JSON dans du CBOR (double-sérialisation intentionnelle)
    cmap!("completed_order" => cmap!(
        "recipe_name" => text(recipe),
        "result"      => text(result_json)
    ))
}

// ─── Messages inter-noeuds ─────────────────────────────────────────────────────

pub fn msg_process_payload(payload: Value) -> Value {
    cmap!("process_payload" => cmap!("payload" => payload))
}

/// Format Python↔Python pour la livraison finale.
pub fn msg_deliver_python(oid: &str, result_json: &str) -> Value {
    cmap!("deliver" => cmap!("order_id" => text(oid), "result" => text(result_json)))
}

pub fn msg_failed_order(oid: &str, message: &str) -> Value {
    cmap!("failed_order" => cmap!("order_id" => text(oid), "message" => text(message)))
}

pub fn msg_announce(
    node_addr: &str,
    capabilities: &[String],
    recipes: &[String],
    recipe_book: &std::collections::HashMap<String, Vec<String>>,
    peers: &[String],
    counter: u64,
    generation: u64,
) -> Value {
    // recipe_book : map nom → [steps] pour la propagation Rust↔Rust.
    // Le binaire ignore les clés inconnues, "recipes" (tableau de noms) reste
    // pour la compatibilité avec lui.
    let book: Vec<(Value, Value)> = recipe_book.iter()
        .map(|(name, steps)| (
            text(name),
            Value::Array(steps.iter().map(|s| text(s)).collect()),
        ))
        .collect();

    cmap!("Announce" => cmap!(
        "node_addr"    => addr_tag(node_addr),
        "capabilities" => Value::Array(capabilities.iter().map(|c| text(c)).collect()),
        "recipes"      => Value::Array(recipes.iter().map(|r| text(r)).collect()),
        "recipe_book"  => Value::Map(book),
        "peers"        => Value::Array(peers.iter().map(|p| addr_tag(p)).collect()),
        "version"      => cmap!("counter" => cbor_int(counter), "generation" => cbor_int(generation))
    ))
}

/// Ping UDP : signale qu'on est vivant, inclut la version connue du destinataire.
pub fn msg_ping(peer_counter: u64, peer_generation: u64) -> Value {
    let ts     = now_micros();
    let secs   = ts / 1_000_000;
    let micros = ts % 1_000_000;
    Value::Map(vec![
        (text("Ping"), Value::Map(vec![
            (text("last_seen"), Value::Tag(1001, Box::new(Value::Map(vec![
                (Value::Integer((-6_i64).into()), cbor_int(micros)),
                (Value::Integer((1_i64).into()),  cbor_int(secs)),
            ])))),
            (text("version"), cmap!(
                "counter"    => cbor_int(peer_counter),
                "generation" => cbor_int(peer_generation)
            )),
        ])),
    ])
}

pub fn msg_recipe_answer(name: &str, steps: Option<&Vec<String>>) -> Value {
    let val = match steps {
        Some(s) => text(format!("{} = {}", name, s.join(" "))),
        None    => cbor_null(),
    };
    cmap!("recipe_answer" => cmap!("recipe" => val))
}

// ─── Params par défaut des steps (depuis config.toml) ────────────────────────

/// Retourne les params CBOR requis par le binary pour un step donné.
pub fn default_step_params(step: &str) -> Value {
    let pairs: Vec<(Value, Value)> = crate::config::get()
        .step_defaults
        .get(step)
        .map(|m| m.iter().map(|(k, v)| (text(k), text(v))).collect::<Vec<_>>())
        .unwrap_or_default();
    Value::Map(pairs)
}
