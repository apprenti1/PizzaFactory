//! État du noeud, serveur TCP, dispatch et handlers des messages entrants.

use anyhow::Result;
use ciborium::value::Value;
use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::net::TcpStream;
use tokio::sync::{oneshot, RwLock};
use std::sync::Arc;

use crate::cmap;
use crate::network::cbor::{
    as_map, as_str, as_array, as_u64, get_key,
    cbor_null, cbor_int, now_micros, text,
};
use crate::network::framing::{send_frame, recv_frame};
use crate::network::messages::{
    msg_order_receipt, msg_order_declined, msg_completed_order,
    msg_announce, msg_recipe_answer, default_step_params,
};

// ─── État partagé ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Default)]
pub struct PeerInfo {
    pub capabilities:       Vec<String>,
    pub recipes:            Vec<String>,
    pub version_counter:    u64,
    pub version_generation: u64,
    pub last_seen:          Option<Instant>,
}

pub type OrderResult = Result<serde_json::Value>;

pub struct NodeState {
    pub addr:            String,
    pub capabilities:    Vec<String>,
    pub recipes:         HashMap<String, Vec<String>>,
    pub peers:           HashMap<String, PeerInfo>,
    pub pending_orders:  HashMap<String, oneshot::Sender<OrderResult>>,
    pub version_counter: u64,
    pub generation:      u64,
}

pub type Shared = Arc<RwLock<NodeState>>;

impl NodeState {
    pub fn new(
        host: &str, port: u16,
        capabilities: Vec<String>,
        recipes: HashMap<String, Vec<String>>,
    ) -> Self {
        Self {
            addr: format!("{host}:{port}"),
            capabilities, recipes,
            peers: HashMap::new(),
            pending_orders: HashMap::new(),
            version_counter: 0,
            generation: SystemTime::now()
                .duration_since(UNIX_EPOCH).unwrap_or_default().as_secs(),
        }
    }

    /// Construit la map capability → adresse (local gagne sur les peers).
    pub fn cap_map(&self) -> HashMap<String, String> {
        let mut map: HashMap<String, String> = self.capabilities.iter()
            .map(|c| (c.clone(), self.addr.clone())).collect();
        for (addr, info) in &self.peers {
            for cap in &info.capabilities {
                map.entry(cap.clone()).or_insert_with(|| addr.clone());
            }
        }
        map
    }

    pub fn build_announce(&self) -> Value {
        msg_announce(
            &self.addr,
            &self.capabilities,
            &self.recipes.keys().cloned().collect::<Vec<_>>(),
            &self.recipes,
            &self.peers.keys().cloned().collect::<Vec<_>>(),
            self.version_counter,
            self.generation,
        )
    }
}

// ─── Parse du fichier de recettes ─────────────────────────────────────────────

pub fn parse_recipes(path: &str) -> Result<HashMap<String, Vec<String>>> {
    let content = std::fs::read_to_string(path)
        .map_err(|e| anyhow::anyhow!("impossible de lire {path}: {e}"))?;
    let mut recipes = HashMap::new();
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') { continue; }
        if let Some((name, steps_str)) = line.split_once('=') {
            let steps: Vec<String> = steps_str.split_whitespace().map(str::to_string).collect();
            if !steps.is_empty() {
                recipes.insert(name.trim().to_string(), steps);
            }
        }
    }
    Ok(recipes)
}

// ─── Dispatch ─────────────────────────────────────────────────────────────────

pub async fn handle_conn(mut stream: tokio::net::TcpStream, state: Shared) -> Result<()> {
    let msg = recv_frame(&mut stream).await?;

    if let Value::Text(s) = &msg {
        if s == "list_recipes" {
            return on_list_recipes(&mut stream, &state).await;
        }
    }

    let Some(pairs) = as_map(&msg) else { return Ok(()) };

    if      let Some(v) = get_key(pairs, "get_recipe")      { on_get_recipe(&mut stream, v, &state).await? }
    else if let Some(v) = get_key(pairs, "order")           { on_order(&mut stream, v, &state).await? }
    else if let Some(v) = get_key(pairs, "process_payload") { on_process_payload(v.clone(), &state).await? }
    else if let Some(v) = get_key(pairs, "deliver")         { on_deliver(v.clone(), &state).await? }
    else if let Some(v) = get_key(pairs, "failed_order")    { on_failed_order(v.clone(), &state).await? }

    Ok(())
}

// ─── Handlers ─────────────────────────────────────────────────────────────────

async fn on_list_recipes(stream: &mut TcpStream, state: &Shared) -> Result<()> {
    let s = state.read().await;
    let caps = s.cap_map();
    let mut pairs: Vec<(Value, Value)> = vec![];

    for (name, steps) in &s.recipes {
        let missing: Vec<Value> = steps.iter()
            .filter(|step| !caps.contains_key(*step))
            .map(|step| text(step)).collect();
        pairs.push((text(name), cmap!("local" => cmap!("missing_actions" => Value::Array(missing)))));
    }
    for info in s.peers.values() {
        for rname in &info.recipes {
            if !pairs.iter().any(|(k, _)| as_str(k) == Some(rname)) {
                pairs.push((text(rname), Value::Map(vec![])));
            }
        }
    }

    send_frame(stream, &cmap!("recipe_list_answer" => cmap!("recipes" => Value::Map(pairs)))).await
}

async fn on_get_recipe(stream: &mut TcpStream, params: &Value, state: &Shared) -> Result<()> {
    let name = as_map(params).and_then(|p| get_key(p, "recipe_name")).and_then(as_str).unwrap_or("");
    let s = state.read().await;
    send_frame(stream, &msg_recipe_answer(name, s.recipes.get(name))).await
}

async fn on_order(stream: &mut TcpStream, params: &Value, state: &Shared) -> Result<()> {
    let name = as_map(params)
        .and_then(|p| get_key(p, "recipe_name"))
        .and_then(as_str).unwrap_or("").to_string();

    let (steps, node_addr) = {
        let s = state.read().await;
        let Some(steps) = s.recipes.get(&name).cloned() else {
            drop(s);
            return send_frame(stream, &msg_order_declined("Unknown recipe")).await;
        };
        let caps = s.cap_map();
        let missing: Vec<&str> = steps.iter()
            .filter(|st| !caps.contains_key(*st))
            .map(String::as_str).collect();
        if !missing.is_empty() {
            let msg = format!("Cannot fulfill '{name}': missing actions {missing:?}");
            drop(s);
            return send_frame(stream, &msg_order_declined(&msg)).await;
        }
        (steps, s.addr.clone())
    };

    let oid = uuid::Uuid::new_v4().to_string();
    send_frame(stream, &msg_order_receipt(&oid)).await?;

    let action_sequence: Vec<Value> = steps.iter()
        .map(|step| cmap!("name" => text(step), "params" => default_step_params(step)))
        .collect();

    let payload = cmap!(
        "order_id"        => text(&oid),
        "order_timestamp" => cbor_int(now_micros()),
        "delivery_host"   => text(&node_addr),
        "action_index"    => cbor_int(0),
        "action_sequence" => Value::Array(action_sequence),
        "content"         => text(""),
        "updates"         => Value::Array(vec![])
    );

    let (tx, rx) = oneshot::channel::<OrderResult>();
    state.write().await.pending_orders.insert(oid.clone(), tx);

    let st = state.clone();
    tokio::spawn(async move {
        if let Err(e) = crate::network::routing::process_order(payload, st).await {
            eprintln!("order routing error: {e}");
        }
    });

    match tokio::time::timeout(Duration::from_secs(30), rx).await {
        Ok(Ok(Ok(result))) => {
            let result_json = serde_json::to_string(&result)?;
            send_frame(stream, &msg_completed_order(&name, &result_json)).await?;
        }
        Ok(Ok(Err(e))) => { send_frame(stream, &msg_order_declined(&e.to_string())).await?; }
        _              => { send_frame(stream, &msg_order_declined("Order timed out")).await?; }
    }
    state.write().await.pending_orders.remove(&oid);
    Ok(())
}

async fn on_process_payload(v: Value, state: &Shared) -> Result<()> {
    let payload = as_map(&v).and_then(|p| get_key(p, "payload")).cloned().unwrap_or(v);
    let st = state.clone();
    tokio::spawn(async move {
        if let Err(e) = crate::network::routing::process_order(payload, st).await {
            eprintln!("process_payload error: {e}");
        }
    });
    Ok(())
}

async fn on_deliver(v: Value, state: &Shared) -> Result<()> {
    let Some(pairs) = as_map(&v) else { return Ok(()) };

    // Format Python : { "order_id": "...", "result": "<json>" }
    if get_key(pairs, "payload").is_none() {
        if let Some(oid) = get_key(pairs, "order_id").and_then(as_str) {
            let oid    = oid.to_string();
            let result: serde_json::Value = serde_json::from_str(
                get_key(pairs, "result").and_then(as_str).unwrap_or("{}")).unwrap_or_default();
            if let Some(tx) = state.write().await.pending_orders.remove(&oid) {
                let _ = tx.send(Ok(result));
            }
        }
        return Ok(());
    }

    // Format binary : { "payload": {...}, "error": null | "msg" }
    if let Some(pv) = get_key(pairs, "payload") {
        let pp  = as_map(pv).unwrap_or(&[]);
        let oid = get_key(pp, "order_id").and_then(as_str).unwrap_or("").to_string();
        let has_error = !matches!(get_key(pairs, "error"), None | Some(Value::Null));

        let idx     = get_key(pp, "action_index").and_then(as_u64).unwrap_or(0) as usize;
        let seq_len = as_array(get_key(pp, "action_sequence").unwrap_or(&cbor_null()))
            .map(|a| a.len()).unwrap_or(0);

        if has_error && idx >= seq_len {
            // Erreur terminale (cas anormal)
            let err = get_key(pairs, "error").and_then(as_str).unwrap_or("erreur");
            if let Some(tx) = state.write().await.pending_orders.remove(&oid) {
                let _ = tx.send(Err(anyhow::anyhow!("{err}")));
            }
        } else if !has_error && idx >= seq_len {
            // Succès complet
            let content = get_key(pp, "content").and_then(as_str).unwrap_or("").to_string();
            let result  = serde_json::json!({ "order_id": oid, "content": content });
            if let Some(tx) = state.write().await.pending_orders.remove(&oid) {
                let _ = tx.send(Ok(result));
            }
        } else {
            // Routing partiel : le binary n'a pas pu traiter le step courant
            // (error != null) ou a délégué en cours de route (error == null).
            // Dans les deux cas, continuer le routing depuis action_index.
            let pv2 = pv.clone(); let st = state.clone();
            tokio::spawn(async move {
                if let Err(e) = crate::network::routing::process_order(pv2, st).await {
                    eprintln!("partial routing error: {e}");
                }
            });
        }
    }
    Ok(())
}

async fn on_failed_order(v: Value, state: &Shared) -> Result<()> {
    let Some(pairs) = as_map(&v) else { return Ok(()) };
    let oid = get_key(pairs, "order_id").and_then(as_str).unwrap_or("").to_string();
    let msg = get_key(pairs, "message").and_then(as_str).unwrap_or("failed").to_string();
    if let Some(tx) = state.write().await.pending_orders.remove(&oid) {
        let _ = tx.send(Err(anyhow::anyhow!("{msg}")));
    }
    Ok(())
}

// ─── Helpers ──────────────────────────────────────────────────────────────────

pub fn extract_str_array(v: Option<&Value>) -> Vec<String> {
    match v {
        Some(Value::Array(items)) => items.iter()
            .filter_map(|i| as_str(i).map(str::to_string)).collect(),
        _ => vec![],
    }
}

pub fn extract_version(v: Option<&Value>) -> (u64, u64) {
    let Some(pairs) = v.and_then(as_map) else { return (0, 0) };
    (
        get_key(pairs, "counter").and_then(as_u64).unwrap_or(0),
        get_key(pairs, "generation").and_then(as_u64).unwrap_or(0),
    )
}
