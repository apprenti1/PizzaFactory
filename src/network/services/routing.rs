//! Algorithme de routing : exécute les steps locaux, forward les steps distants,
//! puis livre le résultat final au delivery_host.

use anyhow::{bail, Result};
use ciborium::value::Value;
use tokio::net::TcpStream;

use crate::cmap;
use crate::network::node::Shared;
use crate::network::cbor::{
    as_map, as_str, as_u64, get_key,
    addr_tag, uuid_tag, cbor_int, now_micros, parse_addr, text,
};
use crate::network::framing::send_frame;
use crate::network::messages::{msg_process_payload, msg_deliver_python, msg_failed_order};

// ─── Point d'entrée ───────────────────────────────────────────────────────────

pub async fn process_order(payload: Value, state: Shared) -> Result<()> {
    let Some(pairs) = as_map(&payload) else { bail!("payload n'est pas un CBOR map") };

    let oid           = get_key(pairs, "order_id").and_then(as_str).unwrap_or("").to_string();
    let order_ts      = get_key(pairs, "order_timestamp").and_then(as_u64).unwrap_or(0);
    let delivery_host = get_key(pairs, "delivery_host").and_then(as_str).unwrap_or("").to_string();
    let mut content   = get_key(pairs, "content").and_then(as_str).unwrap_or("").to_string();
    let mut idx       = get_key(pairs, "action_index").and_then(as_u64).unwrap_or(0) as usize;

    let action_seq: Vec<Value> = match get_key(pairs, "action_sequence") {
        Some(Value::Array(v)) => v.clone(), _ => vec![],
    };
    let mut updates: Vec<Value> = match get_key(pairs, "updates") {
        Some(Value::Array(v)) => v.clone(), _ => vec![],
    };

    let ts = now_micros();
    let (cap_map, self_addr) = {
        let s = state.read().await;
        (s.cap_map(), s.addr.clone())
    };

    while idx < action_seq.len() {
        let sp   = as_map(&action_seq[idx]).unwrap_or(&[]);
        let step = get_key(sp, "name").and_then(as_str).unwrap_or("").to_string();

        match cap_map.get(&step).cloned() {
            None => {
                deliver_failure(&oid, &delivery_host,
                    &format!("{step} not available in network"), &state).await;
                return Ok(());
            }
            Some(target) if target != self_addr => {
                updates.push(cmap!("Forward" => cmap!(
                    "from"      => addr_tag(&self_addr),
                    "to"        => addr_tag(&target),
                    "timestamp" => cbor_int(ts)
                )));
                let is_binary = false;
                let new_payload = build_payload(
                    &oid, order_ts, &delivery_host,
                    idx, &action_seq, &content, &updates, is_binary,
                );
                let (host, port) = parse_addr(&target)?;
                match TcpStream::connect((host.as_str(), port)).await {
                    Ok(mut s) => { send_frame(&mut s, &msg_process_payload(new_payload)).await?; }
                    Err(e)    => {
                        deliver_failure(&oid, &delivery_host,
                            &format!("{step} not available: {e}"), &state).await;
                    }
                }
                return Ok(());
            }
            Some(_) => {
                let out = execute_step_local(&step);
                if !out.is_empty() { content.push_str(out); content.push('\n'); }
                updates.push(cmap!("Action" => cmap!(
                    "action"    => cmap!("name" => text(&step), "params" => cmap!()),
                    "timestamp" => cbor_int(ts)
                )));
                idx += 1;
            }
        }
    }

    // Ajouter l'entrée Deliver finale dans updates
    updates.push(cmap!("Deliver" => cmap!("timestamp" => cbor_int(ts))));

    let updates_json: Vec<serde_json::Value> = updates.iter()
        .map(crate::network::cbor::cbor_to_json).collect();
    let result = serde_json::json!({
        "order_id": oid, "order_timestamp": order_ts, "content": content,
        "updates": updates_json,
    });
    deliver_success(&oid, &delivery_host, result, &state).await;
    Ok(())
}

// ─── Exécution locale ─────────────────────────────────────────────────────────

fn execute_step_local(step: &str) -> &'static str {
    match step {
        "MakeDough" => "Dough: ready",
        _ => "",
    }
}

// ─── Livraison ────────────────────────────────────────────────────────────────

async fn deliver_success(oid: &str, delivery_host: &str, result: serde_json::Value, state: &Shared) {
    let self_addr = state.read().await.addr.clone();
    if delivery_host == self_addr {
        if let Some(tx) = state.write().await.pending_orders.remove(oid) {
            let _ = tx.send(Ok(result));
        }
    } else {
        let json = serde_json::to_string(&result).unwrap_or_default();
        if let Ok((h, p)) = parse_addr(delivery_host) {
            if let Ok(mut s) = TcpStream::connect((h.as_str(), p)).await {
                let _ = send_frame(&mut s, &msg_deliver_python(oid, &json)).await;
            }
        }
    }
}

pub async fn deliver_failure(oid: &str, delivery_host: &str, reason: &str, state: &Shared) {
    let self_addr = state.read().await.addr.clone();
    if delivery_host == self_addr {
        if let Some(tx) = state.write().await.pending_orders.remove(oid) {
            let _ = tx.send(Err(anyhow::anyhow!("{reason}")));
        }
    } else {
        if let Ok((h, p)) = parse_addr(delivery_host) {
            if let Ok(mut s) = TcpStream::connect((h.as_str(), p)).await {
                let _ = send_frame(&mut s, &msg_failed_order(oid, reason)).await;
            }
        }
    }
}

// ─── Construction du payload mis à jour ──────────────────────────────────────

fn build_payload(
    oid: &str, order_ts: u64, delivery_host: &str,
    action_index: usize, action_sequence: &[Value],
    content: &str, updates: &[Value], for_binary: bool,
) -> Value {
    let oid_val = if for_binary { uuid_tag(oid) }          else { text(oid) };
    let dh_val  = if for_binary { addr_tag(delivery_host) } else { text(delivery_host) };
    cmap!(
        "order_id"        => oid_val,
        "order_timestamp" => cbor_int(order_ts),
        "delivery_host"   => dh_val,
        "action_index"    => cbor_int(action_index as u64),
        "action_sequence" => Value::Array(action_sequence.to_vec()),
        "content"         => text(content),
        "updates"         => Value::Array(updates.to_vec())
    )
}
