# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project context

This is a **Rust reimplementation** of the Pizza Factory distributed system. The goal is to re-implement the pre-compiled binary (`c:/Users/elias/Desktop/rust/rust/bin/x86_64-pc-windows-gnu/pizza_factory.exe`) from scratch in Rust, fully wire-compatible with it.

The reference implementations and documentation live one level up in the repo root (`c:/Users/elias/Desktop/rust/rust/`):
- `pizza_factory_py.py` — complete Python reference implementation (wire-compatible with the binary)
- `docs/ARCHITECTURE.md` — full architecture, node internals, routing algorithm, gossip, concurrency model, and Rust-specific guidance
- `docs/PROTOCOL.md` — full protocol spec derived from Wireshark captures (CBOR framing, all message types, binary quirks)
- `docs/CAPABILITIES.md` — the 17 hardcoded capabilities and their required params
- `data/recipes.txt` — 7 pizza recipes in `name = Step1 Step2 ...` format
- `tests/` — Python integration test suites against the binary and Python impl

## Commands

### Build
```bash
cargo build                # debug build
cargo build --release      # release build
cargo run -- --help        # verify CLI
```

### Run a node
```bash
cargo run -- start --host 127.0.0.1:9001 \
  --capabilities MakeDough AddBase \
  --recipes-file ../data/recipes.txt \
  --peer 127.0.0.1:9002
```

### Run a client command
```bash
cargo run -- client --peer 127.0.0.1:9001 list-recipes
cargo run -- client --peer 127.0.0.1:9001 get-recipe margherita
cargo run -- client --peer 127.0.0.1:9001 order pepperoni
cargo run -- list-capabilities
```

### Run tests (Python integration suite)
```bash
# From the repo root
python tests/test_pizza_factory.py          # 41 tests against the binary
python tests/test_pizza_factory_py.py       # 40/41 tests against the Python impl
python tests/test_mixed.py                  # 24 cross-compatibility tests
python tests/test_robustness_complete.py    # robustness/fault-tolerance tests
```

### Stop all running nodes
```bash
python ../stop_all.py
```

## Codebase structure

```
PizzaFactory/
├── src/
│   ├── main.rs       # Entry point: parse CLI, dispatch to commands
│   ├── cli.rs        # clap CLI definitions: Cli, StartArgs, ClientArgs, ClientAction
│   ├── commands.rs   # Command handlers (all stubs with TODO — primary implementation target)
│   └── parsers.rs    # Duration ("2s", "500ms", "1m") and gossip_rate (0.0–1.0) parsers
└── Cargo.toml        # tokio, clap, ciborium, serde_json, uuid, anyhow, tracing
```

**Current state:** `commands.rs` is all stubs. The CLI structure and parsers are complete.

## Protocol — critical facts

All node↔node and client↔node communication uses **TCP + 4-byte big-endian length prefix + CBOR**.

**CBOR tags used by the binary:**
- Tag 37 = UUID (encoded as a 36-char string, not bytes)
- Tag 260 = network address (encoded as `"127.0.0.1:PORT"` string)

**Key message types:**
- `list_recipes` → request is a bare CBOR text string (not a map), response is `recipe_list_answer`
- `get_recipe` → `{"get_recipe": {"recipe_name": "..."}}`
- `order` → receives `order_receipt` first, then `completed_order` or `order_declined`
- `process_payload` → inter-node routing with full payload (order_id, action_sequence, action_index, content, updates, delivery_host)
- `deliver` → from last node to delivery_host: format is `{"deliver": {"payload": {...}, "error": null|"msg"}}`
- `Announce` (gossip) → binary uses UDP SpotUdp0, **not** TCP Announce

**`result` in `completed_order` is a JSON string inside CBOR** (double-serialized, intentional).

## Rust architecture guidance

From `docs/ARCHITECTURE.md` section 10 — recommended Tokio structure:

```rust
struct NodeState {
    capabilities:   Vec<String>,
    recipes:        HashMap<String, Vec<String>>,
    peers:          HashMap<String, PeerInfo>,
    pending_orders: HashMap<String, oneshot::Sender<OrderResult>>,
}
// Wrapped in Arc<RwLock<NodeState>> or Arc<Mutex<NodeState>>
```

**Tasks to spawn:**
- TCP accept loop (spawn one task per connection)
- Gossip task (periodic Announce broadcast)
- Cleanup task (expire stale peers based on `refresh_timeout`)
- Order processing is async, no dedicated thread needed

## Known gotchas

- **Ports 1042 and 1043** are intercepted by AV/driver on this Windows machine — avoid them in tests.
- **`AddGarlic` params:** `{"cloves": "3"}` — the value must be a **string**, not an integer.
- **`AddBase` params:** `{"base_type": "tomato"}` is required or the binary returns `Missing parameter`.
- **Gossip incompatibility:** the binary uses UDP SpotUdp0 for peer discovery; it rejects TCP Announce on its main port. Binary↔binary gossip works automatically; Python→binary requires `--static-peer`.
- **`ciborium`** is the CBOR library in Cargo.toml — verify it correctly handles CBOR tags 37 and 260 as strings.
