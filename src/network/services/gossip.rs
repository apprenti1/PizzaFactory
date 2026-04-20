use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::net::UdpSocket;
use ciborium::value::Value;

use crate::network::node::{Shared, PeerInfo, extract_str_array, extract_version};
use crate::network::cbor::{as_map, as_str, as_array, get_key, parse_addr};
use crate::network::messages::msg_ping;

pub type SharedUdp = Arc<UdpSocket>;

// ─── Helpers UDP ──────────────────────────────────────────────────────────────

async fn send_udp(socket: &UdpSocket, msg: &Value, addr: &str) -> bool {
    let Ok((host, port)) = parse_addr(addr) else { return false };
    let mut buf = Vec::new();
    if ciborium::ser::into_writer(msg, &mut buf).is_err() { return false }
    socket.send_to(&buf, (host.as_str(), port)).await.is_ok()
}

fn decode_udp(buf: &[u8]) -> Option<Value> {
    ciborium::de::from_reader(buf).ok()
}

// ─── Listener UDP ─────────────────────────────────────────────────────────────

pub async fn udp_listen_task(socket: SharedUdp, state: Shared) {
    let mut buf = vec![0u8; 65535];// 64KB max UDP size
    loop {
        let result = socket.recv_from(&mut buf).await;
        let (n, from) = match result {
            Ok(val) => val,
            Err(_)  => continue,
        };
        let Some(msg) = decode_udp(&buf[..n]) else { continue };
        let from_addr = from.to_string();

        let Some(pairs) = as_map(&msg) else { continue };

        if let Some(announce) = get_key(pairs, "Announce") {
            // Un noeud nous annonce son existence et partage ses infos
            on_udp_announce(announce.clone(), &from_addr, &socket, &state).await;
        } else if let Some(ping) = get_key(pairs, "Ping") {
            // Un noeud nous signale qu'il est toujours vivant — on répond avec un Pong
            on_udp_ping(ping.clone(), &from_addr, &socket, &state).await;
        } else if get_key(pairs, "Pong").is_some() {
            // Réponse à notre Ping — on met à jour last_seen
            on_udp_pong(&from_addr, &state).await;
        }
    }
}

async fn on_udp_announce(v: Value, from_addr: &str, socket: &UdpSocket, state: &Shared) {
    let Some(pairs) = as_map(&v) else { return };
    let addr = get_key(pairs, "node_addr").and_then(as_str).unwrap_or("").to_string();
    if addr.is_empty() { return; }

    let capabilities    = extract_str_array(get_key(pairs, "capabilities"));
    let recipes         = extract_str_array(get_key(pairs, "recipes"));
    let announced_peers = extract_str_array(get_key(pairs, "peers"));
    let (counter, generation) = extract_version(get_key(pairs, "version"));

    // Extraire le livre de recettes complet (Rust↔Rust seulement, ignoré par le binaire)
    let recipe_book: Vec<(String, Vec<String>)> = get_key(pairs, "recipe_book")
        .and_then(as_map)
        .map(|book| book.iter().filter_map(|(k, v)| {
            let name  = as_str(k)?.to_string();
            let steps = as_array(v)?
                .iter().filter_map(|s| as_str(s).map(str::to_string)).collect();
            Some((name, steps))
        }).collect())
        .unwrap_or_default();

    let respond_to = {
        let mut s = state.write().await;
        if addr == s.addr { return; }

        for (name, steps) in &recipe_book {
            if steps.is_empty() { continue; }
            s.recipes.entry(name.clone()).or_insert_with(|| steps.clone());
        }

        if let Some(e) = s.peers.get(&addr) {
            if e.version_generation == generation && e.version_counter >= counter {
                return;
            }
        }

        let self_addr = s.addr.clone();
        let peer = s.peers.entry(addr.clone()).or_default();
        peer.capabilities = capabilities;
        peer.recipes = recipes;
        peer.version_counter = counter;
        peer.version_generation = generation;
        peer.last_seen = Some(Instant::now());

        for p in announced_peers {
            if p != self_addr && !s.peers.contains_key(&p) {
                s.peers.insert(p, PeerInfo::default());
            }
        }

        from_addr.to_string()
    };

    let ann = state.read().await.build_announce();
    send_udp(socket, &ann, &respond_to).await;
}

async fn on_udp_ping(v: Value, from_addr: &str, socket: &UdpSocket, state: &Shared) {
    if let Some(peer) = state.write().await.peers.get_mut(from_addr) {
        peer.last_seen = Some(Instant::now());
    }
    // Pong = echo exact du contenu du Ping reçu
    let pong = Value::Map(vec![(crate::network::cbor::text("Pong"), v)]);
    send_udp(socket, &pong, from_addr).await;
}

async fn on_udp_pong(from_addr: &str, state: &Shared) {
    if let Some(peer) = state.write().await.peers.get_mut(from_addr) {
        peer.last_seen = Some(Instant::now());
    }
}

// ─── Gossip périodique (Announce UDP) ────────────────────────────────────────

pub async fn gossip_task(socket: SharedUdp, state: Shared, interval: Duration, rate: f64) {
    // Announce initial vers tous les peers connus (ceux passés via --peer)
    {
        let (ann, targets) = {
            let s = state.read().await;
            (s.build_announce(), s.peers.keys().cloned().collect::<Vec<_>>())
        };
        for peer in &targets {
            send_udp(&socket, &ann, peer).await;
        }
    }
    tokio::time::sleep(Duration::from_millis(300)).await;

    loop {
        if rand_f64() <= rate {
            let (ann, targets) = {
                let s = state.read().await;
                (s.build_announce(), s.peers.keys().cloned().collect::<Vec<_>>())
            };
            for target in &targets {
                send_udp(&socket, &ann, target).await;
            }
            state.write().await.version_counter += 1;
        }
        tokio::time::sleep(interval).await;
    }
}

// ─── Ping périodique (keepalive) ─────────────────────────────────────────────

pub async fn ping_task(socket: SharedUdp, state: Shared, interval: Duration) {
    loop {
        tokio::time::sleep(interval).await;

        let peers: Vec<(String, u64, u64)> = state.read().await.peers.iter()
            .map(|(addr, info)| (addr.clone(), info.version_counter, info.version_generation))
            .collect();

        for (addr, counter, generation) in peers {
            let ping = msg_ping(counter, generation);
            send_udp(&socket, &ping, &addr).await;
        }
    }
}

// ─── Cleanup (suppression des peers morts) ───────────────────────────────────

pub async fn cleanup_task(state: Shared, delay: Duration, timeout: Duration) {
    loop {
        tokio::time::sleep(delay).await;
        let now = Instant::now();
        state.write().await.peers.retain(|_, info| {
            info.last_seen.map_or(true, |t| now.duration_since(t) <= timeout)
        });
    }
}

// ─── Helper ───────────────────────────────────────────────────────────────────

fn rand_f64() -> f64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH)
        .unwrap_or_default().subsec_nanos();
    (nanos as f64) / 1_000_000_000.0
}
