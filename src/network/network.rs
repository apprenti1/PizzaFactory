// ─── Utils ────────────────────────────────────────────────────────────────────
#[path = "utils/framing.rs"]
pub mod framing;

#[path = "utils/cbor.rs"]
pub mod cbor;

#[path = "utils/messages.rs"]
pub mod messages;

// ─── Services ─────────────────────────────────────────────────────────────────
#[path = "services/node.rs"]
pub mod node;

#[path = "services/routing.rs"]
pub mod routing;

#[path = "services/gossip.rs"]
pub mod gossip;
