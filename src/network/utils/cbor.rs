//! Helpers CBOR : construction de valeurs, extraction, utilitaires réseau.

use anyhow::{Context, Result};
use ciborium::value::Value;
use std::time::{SystemTime, UNIX_EPOCH};

// ─── Tags CBOR spéciaux utilisés par le binary ────────────────────────────────

pub const TAG_UUID: u64 = 37;   // UUID encodé comme string 36 chars
pub const TAG_ADDR: u64 = 260;  // Adresse réseau encodée comme "host:port"

// ─── Constructeurs ────────────────────────────────────────────────────────────

pub fn text(s: impl Into<String>) -> Value { Value::Text(s.into()) }
pub fn uuid_tag(uid: &str)  -> Value { Value::Tag(TAG_UUID, Box::new(text(uid))) }
pub fn addr_tag(addr: &str) -> Value { Value::Tag(TAG_ADDR, Box::new(text(addr))) }
pub fn cbor_null()          -> Value { Value::Null }
pub fn cbor_int(n: u64)     -> Value { Value::Integer(n.into()) }

/// Construit un CBOR map depuis des paires ("clé", valeur).
/// Utiliser via la macro `cmap!`.
#[macro_export]
macro_rules! cmap {
    ($($k:expr => $v:expr),* $(,)?) => {
        ciborium::value::Value::Map(vec![
            $( (ciborium::value::Value::Text($k.to_string()), $v), )*
        ])
    };
}

// ─── Extraction ───────────────────────────────────────────────────────────────

/// Extrait un &str depuis Text ou un Tag wrappant du Text.
pub fn as_str(v: &Value) -> Option<&str> {
    match v {
        Value::Text(s)       => Some(s),
        Value::Tag(_, inner) => as_str(inner),
        _ => None,
    }
}

/// Extrait les paires d'un CBOR Map.
pub fn as_map(v: &Value) -> Option<&[(Value, Value)]> {
    match v {
        Value::Map(pairs) => Some(pairs.as_slice()),
        _ => None,
    }
}

/// Cherche une clé string dans un map CBOR.
pub fn get_key<'a>(map: &'a [(Value, Value)], key: &str) -> Option<&'a Value> {
    map.iter().find_map(|(k, v)| {
        if as_str(k)? == key { Some(v) } else { None }
    })
}

pub fn as_u64(v: &Value) -> Option<u64> {
    match v {
        Value::Integer(n)    => Some(i128::from(*n) as u64),
        Value::Tag(_, inner) => as_u64(inner),
        _ => None,
    }
}

pub fn as_array(v: &Value) -> Option<&[Value]> {
    match v {
        Value::Array(items) => Some(items.as_slice()),
        _ => None,
    }
}

// ─── Conversion CBOR → serde_json ────────────────────────────────────────────

/// Convertit un CBOR Value en serde_json::Value pour l'affichage client.
/// Les tags CBOR (UUID, adresse) sont rendus comme leur valeur textuelle.
pub fn cbor_to_json(v: &Value) -> serde_json::Value {
    match v {
        Value::Text(s)      => serde_json::Value::String(s.clone()),
        Value::Integer(n)   => serde_json::json!(i128::from(*n)),
        Value::Bool(b)      => serde_json::Value::Bool(*b),
        Value::Null         => serde_json::Value::Null,
        Value::Float(f)     => serde_json::json!(f64::from(*f)),
        Value::Bytes(b)     => serde_json::Value::Array(b.iter().map(|n| serde_json::json!(n)).collect()),
        Value::Tag(_, inner) => cbor_to_json(inner),
        Value::Array(items) => serde_json::Value::Array(items.iter().map(cbor_to_json).collect()),
        Value::Map(pairs)   => {
            let mut map = serde_json::Map::new();
            for (k, v) in pairs {
                let key = as_str(k).unwrap_or("?").to_string();
                map.insert(key, cbor_to_json(v));
            }
            serde_json::Value::Object(map)
        }
        _ => serde_json::Value::Null,
    }
}

// ─── Utilitaires réseau et temps ──────────────────────────────────────────────

/// Parse "host:port" → (String, u16).
pub fn parse_addr(addr: &str) -> Result<(String, u16)> {
    let (h, p) = addr.rsplit_once(':').context("format attendu : host:port")?;
    Ok((h.to_string(), p.parse().context("port invalide")?))
}

/// Timestamp en microsecondes depuis l'epoch UNIX.
pub fn now_micros() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_micros() as u64
}
