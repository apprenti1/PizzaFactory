//! Les 5 commandes exposées à la CLI.

use anyhow::Result;
use ciborium::value::Value;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::{TcpListener, TcpStream, UdpSocket};
use tokio::sync::RwLock;

use crate::network::{
    cbor::{as_map, as_str, as_array, get_key, parse_addr},
    framing::{send_frame, recv_frame},
    messages::{msg_list_recipes, msg_get_recipe, msg_order},
    node::{NodeState, handle_conn, parse_recipes},
    gossip::{udp_listen_task, gossip_task, ping_task, cleanup_task},
};

// ─── start_node ───────────────────────────────────────────────────────────────

/// Démarre un noeud Pizza Factory (tourne jusqu'à l'arrêt du process).
pub async fn start_node(args: crate::cli::StartArgs) -> Result<()> {
    let (host, port) = parse_addr(&args.host.to_string())?;

    let recipes = match &args.recipes_file {
        Some(path) => parse_recipes(path.to_str().unwrap_or(""))?,
        None       => std::collections::HashMap::new(),
    };

    let capabilities: Vec<String> = args.capabilities.iter()// on transforme le vec en iter
        .flat_map(|c| c.split(',')// split transforme le string en iter de str
        .map(|s| s.trim().to_string()))// sur chaque element on trim
        .filter(|s| !s.is_empty())// on enleve les éléments vides
        .collect();// on recupere le tout en vec pour le mettre dans capabilities


        /*
        
        ● Arc<RwLock<NodeState>> c'est deux wrappers imbriqués :

        RwLock — protège l'accès concurrent. Plusieurs tâches Tokio lisent/écrivent state en même temps, sans se marcher dessus :
        - .read().await → plusieurs lecteurs simultanés OK
        - .write().await → accès exclusif, bloque les autres
        
        Arc — permet de partager le même state entre plusieurs tâches. Sans Arc, chaque tokio::spawn prendrait possession de state et les autres ne pourraient
        plus y accéder. Arc garde le state en vie tant qu'au moins une tâche le référence, et le libère quand toutes ont terminé.

        Le .clone() sur un Arc ne copie pas le NodeState — il crée juste un nouveau pointeur vers le même objet en mémoire.

         */
    let state = Arc::new(RwLock::new(
        NodeState::new(&host, port, capabilities, recipes)
    ));

    // Enregistre les --peer directement comme peers connus
    {
        let mut s = state.write().await;
        for addr in args.peer.iter().map(SocketAddr::to_string) {
            s.peers.entry(addr).or_default();
        }
    }

    let udp = Arc::new(UdpSocket::bind((host.as_str(), port)).await?);

    println!("Node listening on {}", args.host);

    tokio::spawn(udp_listen_task(udp.clone(), state.clone()));
    tokio::spawn(gossip_task(udp.clone(), state.clone(), args.gossip_interval, args.gossip_rate));
    tokio::spawn(ping_task(udp.clone(), state.clone(), Duration::from_millis(500)));
    tokio::spawn(cleanup_task(state.clone(), args.refresh_delay, args.refresh_timeout));

    let listener = TcpListener::bind((host.as_str(), port)).await?;
    loop {
        let (conn, _) = listener.accept().await?;
        let st = state.clone();
        tokio::spawn(async move {
            if let Err(e) = handle_conn(conn, st).await {
                let msg = e.to_string();
                if !msg.contains("read frame header") && !msg.contains("early eof") {
                    eprintln!("connection error: {msg}");
                }
            }
        });
    }
}

// ─── start_node_with_state ────────────────────────────────────────────────────

/// Variante de start_node qui prend un state déjà construit (depuis le TUI).
pub async fn start_node_with_state(
    args: crate::cli::StartArgs,
    state: crate::network::node::Shared,
) -> Result<()> {
    let (host, port) = parse_addr(&args.host.to_string())?;
    let udp = Arc::new(UdpSocket::bind((host.as_str(), port)).await?);

    tokio::spawn(udp_listen_task(udp.clone(), state.clone()));
    tokio::spawn(gossip_task(udp.clone(), state.clone(), args.gossip_interval, args.gossip_rate));
    tokio::spawn(ping_task(udp.clone(), state.clone(), Duration::from_millis(500)));
    tokio::spawn(cleanup_task(state.clone(), args.refresh_delay, args.refresh_timeout));

    let listener = TcpListener::bind((host.as_str(), port)).await?;
    loop {
        let (conn, _) = listener.accept().await?;
        let st = state.clone();
        tokio::spawn(async move {
            if let Err(e) = handle_conn(conn, st).await {
                let msg = e.to_string();
                if !msg.contains("read frame header") && !msg.contains("early eof") {
                    eprintln!("connection error: {msg}");
                }
            }
        });
    }
}

// ─── send_list_recipes ────────────────────────────────────────────────────────

/// Envoie `list_recipes` et affiche les recettes disponibles.
pub async fn send_list_recipes(peer: SocketAddr) -> Result<()> {
    let (host, port) = parse_addr(&peer.to_string())?;
    let mut s = TcpStream::connect((host.as_str(), port)).await?;
    send_frame(&mut s, &msg_list_recipes()).await?;
    let resp = recv_frame(&mut s).await?;

    let pairs  = as_map(&resp).ok_or_else(|| anyhow::anyhow!("réponse invalide"))?;
    let answer = get_key(pairs, "recipe_list_answer").ok_or_else(|| anyhow::anyhow!("pas de recipe_list_answer"))?;
    let ans    = as_map(answer).ok_or_else(|| anyhow::anyhow!("format invalide"))?;
    let rp     = get_key(ans, "recipes").ok_or_else(|| anyhow::anyhow!("pas de recipes"))?;
    let recipe_pairs = as_map(rp).ok_or_else(|| anyhow::anyhow!("format recipes invalide"))?;

    println!("Available recipes:");
    let mut names: Vec<(&str, &Value)> = recipe_pairs.iter()
        .filter_map(|(k, v)| as_str(k).map(|n| (n, v))).collect();
    names.sort_by_key(|(n, _)| *n);

    for (name, status) in names {
        match as_map(status) {
            Some(sp) if sp.is_empty() => println!("⚠️  {name}"),
            Some(sp) => {
                if let Some(local) = get_key(sp, "local") {
                    let missing: Vec<&str> = as_map(local)
                        .and_then(|lp| get_key(lp, "missing_actions"))
                        .and_then(as_array)
                        .map(|arr| arr.iter().filter_map(as_str).collect())
                        .unwrap_or_default();
                    if missing.is_empty() { println!("✅ {name}"); }
                    else                  { println!("❌ {name} (missing actions: {missing:?})"); }
                } else {
                    println!("⚠️  {name}");
                }
            }
            None => println!("⚠️  {name}"),
        }
    }
    Ok(())
}

// ─── send_get_recipe ──────────────────────────────────────────────────────────

/// Envoie `get_recipe` et affiche la définition de la recette.
pub async fn send_get_recipe(peer: SocketAddr, name: String) -> Result<()> {
    let (host, port) = parse_addr(&peer.to_string())?;
    let mut s = TcpStream::connect((host.as_str(), port)).await?;
    send_frame(&mut s, &msg_get_recipe(&name)).await?;
    let resp = recv_frame(&mut s).await?;

    let pairs  = as_map(&resp).ok_or_else(|| anyhow::anyhow!("réponse invalide"))?;
    let answer = get_key(pairs, "recipe_answer").ok_or_else(|| anyhow::anyhow!("pas de recipe_answer"))?;
    let ans    = as_map(answer).ok_or_else(|| anyhow::anyhow!("format invalide"))?;

    match get_key(ans, "recipe") {
        Some(Value::Null) | None => println!("{name} not found on {peer}"),
        Some(v) => {
            println!("{name} found on {peer}");
            println!("\t{}", as_str(v).unwrap_or(""));
        }
    }
    Ok(())
}

// ─── send_order ───────────────────────────────────────────────────────────────

/// Envoie `order` et affiche le résultat en streaming jusqu'à la completion.
pub async fn send_order(peer: SocketAddr, recipe: String) -> Result<()> {
    let (host, port) = parse_addr(&peer.to_string())?;
    let mut s = TcpStream::connect((host.as_str(), port)).await?;
    send_frame(&mut s, &msg_order(&recipe)).await?;

    loop {
        let msg = recv_frame(&mut s).await?;
        let Some(pairs) = as_map(&msg) else { break };

        if let Some(v) = get_key(pairs, "order_receipt") {
            let oid = as_map(v).and_then(|p| get_key(p, "order_id")).and_then(as_str).unwrap_or("?");
            println!("Order receipt {oid}; waiting for completion...");
        } else if let Some(v) = get_key(pairs, "order_declined") {
            let reason = as_map(v).and_then(|p| get_key(p, "message")).and_then(as_str).unwrap_or("?");
            println!("Order of '{recipe}' declined: {reason}");
            break;
        } else if let Some(v) = get_key(pairs, "completed_order") {
            let cp         = as_map(v).unwrap_or(&[]);
            let result_str = get_key(cp, "result").and_then(as_str).unwrap_or("{}");
            println!("Order completed successfully");
            println!("Recipe {recipe}:");
            match serde_json::from_str::<serde_json::Value>(result_str) {
                Ok(json) => println!("{}", serde_json::to_string_pretty(&json)?),
                Err(_)   => println!("{result_str}"),
            }
            break;
        } else {
            break;
        }
    }
    Ok(())
}

// ─── list_capabilities ────────────────────────────────────────────────────────

/// Affiche la liste statique des capabilities reconnues (depuis config.toml).
pub fn list_capabilities() {
    println!("Available actions:");
    for cap in &crate::config::get().capabilities.list {
        println!("- {cap}");
    }
}
