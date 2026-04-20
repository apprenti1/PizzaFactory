# Pizza Factory — Documentation du protocole de communication

Analyse complète basée sur capture Wireshark (out.pcapng → out.json, 566 MB).

---

## Vue d'ensemble de la stack

```
┌──────────────────────────────────────────────────┐
│              Client CLI                           │
│  (list-recipes / get-recipe / order)              │
└──────────────┬───────────────────────────────────┘
               │  TCP + 4-byte BE len + CBOR
               ▼
┌──────────────────────────────────────────────────┐
│              Noeud Pizza Factory                   │
│  (port TCP configurable, ex: 1019)               │
└──────┬─────────────────────────────┬─────────────┘
       │                             │
       │  TCP + 4-byte BE len + CBOR │  TCP + 4-byte LE len + SpotUdp0
       │  (gossip Announce)          │  (gossip binaire chiffré)
       ▼                             ▼
┌─────────────────┐        ┌──────────────────────┐
│  Noeud voisin 1  │  ←───→ │  Noeud voisin 2 / N   │
└─────────────────┘        └──────────────────────┘
```

---

## 1. Transport principal — TCP + CBOR (client ↔ noeud, noeud ↔ noeud)

### Framing

```
┌──────────────────┬─────────────────────────────┐
│ Length (4 bytes) │  CBOR Payload (Length bytes) │
│  Big-endian u32  │                              │
└──────────────────┴─────────────────────────────┘
```

- Connexion TCP persistante (une connexion par échange logique)
- Pas de multiplexage — 1 requête → 1 réponse (sauf order qui envoie en streaming)
- Encodage : **CBOR** (RFC 7049), pas JSON
- CBOR tag 260 = adresse réseau (string `"127.0.0.1:PORT"`)
- CBOR tag 37  = UUID (string 36 chars `"xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx"`)

---

## 2. Messages client ↔ noeud

### 2.1 `list_recipes` — Lister les recettes

**Requête** (13 bytes)
```
CBOR: text("list_recipes")
HEX:  6c 6c 69 73 74 5f 72 65 63 69 70 65 73
```
Note : encodé comme une simple chaîne CBOR (pas un map).

**Réponse — aucune recette connue** (30 bytes)
```
CBOR: {"recipe_list_answer": {"recipes": {}}}
ASCII décodé: .rrecipe_list_answer.grecipes.
```

**Réponse — recettes connues, toutes les capabilities disponibles** (280 bytes)
```json
{
  "recipe_list_answer": {
    "recipes": {
      "diavola":         {"local": {"missing_actions": []}},
      "hawaienne":       {"local": {"missing_actions": []}},
      "margherita":      {"local": {"missing_actions": []}},
      "pepperoni":       {"local": {"missing_actions": []}},
      "poulet_bbq":      {"local": {"missing_actions": []}},
      "quatre_fromages": {"local": {"missing_actions": []}},
      "veggie":          {"local": {"missing_actions": []}}
    }
  }
}
```
- `missing_actions: []` → toutes les étapes sont joignables → affichage ✅
- `missing_actions: ["MakeDough"]` → première étape manquante → affichage ❌

**Mapping affichage CLI :**
| `missing_actions` | Symbole | Signification |
|---|---|---|
| `[]` (vide) | ✅ | Toutes les capabilities résolvables |
| `["MakeDough"]` | ❌ | Première étape manquante |
| (pas dans `local`, vient d'un autre noeud) | ⚠️ | Recette connue via gossip uniquement |

---

### 2.2 `get_recipe` — Obtenir une recette

**Requête**
```json
{"get_recipe": {"recipe_name": "margherita"}}
```
```
HEX: a1 6a 67 65 74 5f 72 65 63 69 70 65 a1 6b 72 65 63 69 70 65 5f 6e 61 6d 65 6a 6d 61 72 67 68 65 72 69 74 61
```

**Réponse — recette trouvée**
```json
{"recipe_answer": {"recipe": "margherita = MakeDough AddBase ..."}}
```

**Réponse — recette inconnue** (`recipe: null` en CBOR)
```json
{"recipe_answer": {"recipe": null}}
```
```
HEX: a1 6d 72 65 63 69 70 65 5f 61 6e 73 77 65 72 a1 66 72 65 63 69 70 65 f6
                                                                           ^^ CBOR null (0xf6)
```

---

### 2.3 `order` — Passer une commande

**Requête**
```json
{"order": {"recipe_name": "pepperoni"}}
```
```
HEX: a1 65 6f 72 64 65 72 a1 6b 72 65 63 69 70 65 5f 6e 61 6d 65 69 70 65 70 70 65 72 6f 6e 69
```

**Réponse 1 — accusé de réception (immédiat)**
```json
{"order_receipt": {"order_id": "ff7d7c6a-73fc-4762-adc8-7d671a242e4d"}}
```
- UUID encodé avec CBOR tag 37

**Réponse 2+ — mises à jour de progression** (streaming)
```json
{
  "order_update": {
    "order_id": "ff7d7c6a-...",
    "update_type": "Action",       // ou "Forward" ou "Deliver"
    "node": "127.0.0.1:1019",
    "action": "MakeDough"
  }
}
```
Types d'update : `Action` (exécution locale), `Forward` (routage vers noeud suivant), `Deliver` (livraison finale).

**Réponse — commande refusée (recette inconnue)**
```json
{"order_declined": {"message": "Unknown recipe"}}
```
```
HEX: a1 6e 6f 72 64 65 72 5f 64 65 63 6c 69 6e 65 64 a1 67 6d 65 73 73 61 67 65 6e 55 6e 6b 6e 6f 77 6e 20 72 65 63 69 70 65
```
Note : exit code du client = 0 même en cas d'erreur (pas d'erreur au niveau OS).

---

## 3. Messages inter-noeuds — Gossip épidémique

### 3.1 `Announce` — Annonce de capabilities

Envoyé par chaque noeud à ses voisins, propagé transitivement (epidemic gossip).

**Structure CBOR :**
```json
{
  "Announce": {
    "node_addr": "127.0.0.1:1020",
    "capabilities": [
      "AddCheese", "AddPepperoni", "AddMushrooms",
      "AddHam", "AddOnion", "AddBellPepper"
    ],
    "recipes": [
      "pepperoni", "quatre_fromages", "diavola",
      "margherita", "veggie", "hawaienne", "poulet_bbq"
    ],
    "peers": ["127.0.0.1:1019"],
    "version": {
      "counter": 1,
      "generation": 1772613821
    }
  }
}
```

Propagation :
- Topologie initiale : noeud → seed peer (`--peer`)
- Ensuite : propagation épidémique à tous les pairs connus
- Fréquence : `--gossip-interval` (ex: `1s`)
- Probabilité : `--gossip-rate` (0.0 = désactivé, 1.0 = toujours)
- Version vector : `counter` incrémenté à chaque changement, `generation` = timestamp de démarrage

### 3.2 `process_payload` — Routage d'une action de pizza

Quand un noeud reçoit une commande `order` et que l'action suivante est sur un autre noeud, il envoie ce message au noeud compétent :

```json
{
  "process_payload": {
    "payload": {
      "order_id": "ff7d7c6a-73fc-4762-adc8-7d671a242e4d",
      "order_timestamp": 1758...,
      "delivery_host": "127.0.0.1:1019",
      "action_index": 0,
      "action_sequence": [
        {"name": "MakeDough", "params": {}},
        {"name": "AddBase",   "params": {}},
        ...
      ],
      "content": "",
      "updates": []
    }
  }
}
```

- `delivery_host` = noeud client à notifier des updates
- `action_index` = index de l'action à exécuter sur ce noeud
- `action_sequence` = séquence complète restante
- `content` = résultat accumulé (chaîne de production)
- `updates` = historique des étapes déjà exécutées

---

## 4. Protocole SpotUdp0 (gossip UDP binaire)

Observé en parallèle du gossip TCP, probablement utilisé pour les heartbeats / synchronisation d'état entre noeuds.

**Framing :** 4 bytes little-endian length prefix (≠ TCP CBOR qui utilise big-endian)

**Paquet de 44 bytes :**
```
Offset  Len  Description
──────  ───  ────────────────────────────────────────
0       8    Magic : "SpotUdp0" (ASCII)
8       8    Node/session ID (opaque, ex: c5d08b0bce1f294a)
16      4    Type/version field (ex: 00010004)
20      24   Payload chiffré ou compressé (opaque)
```

Exemple :
```
53 70 6f 74 55 64 70 30   = "SpotUdp0"
c5 d0 8b 0b ce 1f 29 4a   = session ID
00 01 00 04               = type flags
48 95 c2 03 8c d1 5d 99   = payload (24 bytes)
4c fb ad 41 ba b5 09 75
a7 21 93 63 79 c2 eb cb
```

Des paquets de 44 bytes opaque (sans magic visible) apparaissent aussi, probablement du gossip chiffré.

---

## 5. Connexions WebSocket — Keepalive

Des échanges WebSocket PING/PONG sont observés sur certaines connexions (probablement TUI ou inter-noeuds) :

**PING (client → serveur, masqué conformément RFC 6455) :**
```
89 80 2c a3 bc d4
^^ ^^ ^^^^^^^^^^ masking key (4 bytes)
|  |
|  MASK=1, payload_len=0
FIN=1, opcode=9 (PING)
```

**PONG (serveur → client, sans masque) :**
```
8a 00
^^ ^^
|  MASK=0, payload_len=0
FIN=1, opcode=10 (PONG)
```

Trafic de données WebSocket binaire (`opcode=2`) également observé sur ces connexions.

---

## 6. Trafic réseau non lié à pizza_factory

Observé dans la capture mais NON produit par pizza_factory :

| Protocole | Source | Rôle |
|---|---|---|
| SSDP/UDP 1900 | OS / drivers | UPnP M-SEARCH (Chromecast, etc.) |
| mDNS/UDP 5353 | OS | Multicast DNS (Bonjour) |
| HTTP/gRPC (port 65468) | IDE Codeium | LanguageServerService (ProgressBars, Heartbeat) |
| JSON-RPC over HTTP | IDE LSP | `$/setTrace` etc. |

---

## 7. Résumé de la stack par contexte

| Contexte | Transport | Framing | Sérialisation |
|---|---|---|---|
| Client → Noeud (commandes) | TCP | 4B big-endian length | CBOR |
| Noeud → Client (réponses) | TCP | 4B big-endian length | CBOR |
| Noeud → Noeud (gossip Announce) | TCP | 4B big-endian length | CBOR |
| Noeud → Noeud (routage order) | TCP | 4B big-endian length | CBOR |
| Noeud → Noeud (heartbeat gossip) | TCP/UDP | 4B little-endian length | SpotUdp0 + binaire |
| TUI (start-tui) | TCP (WebSocket) | WS frames | Binaire (opaque) |

---

## 8. Cycle de vie d'une commande `order pepperoni`

```
Client                Node1019              Node1020              Node1021
  │                      │                     │                     │
  │──order(pepperoni)──→│                     │                     │
  │←─order_receipt(UUID)─│                     │                     │
  │                      │                     │                     │
  │                      │──process_payload──→│                     │
  │                      │  (MakeDough, idx=0) │                     │
  │                      │                     │  (MakeDough exec)   │
  │←──order_update(Action: MakeDough)──────────│                     │
  │                      │                     │──process_payload──→│
  │                      │                     │   (AddBase, idx=1)  │
  │←──order_update(Forward: Node1019→1020)─────│                     │
  │                      │                     │  (AddCheese exec)   │
  ...                   ...                   ...                   ...
  │←──order_update(Deliver)───────────────────────────────────────────│
```

---

## 9. Notes sur les ports

- Ports pizza_factory : configurable via `--host`, typiquement 1010–2000
- **Ports 1042 et 1043** : corrompus sur cette machine Windows (interceptés par driver/AV) — renvoient `early eof` malgré bind TCP réussi
- Connexion client : port éphémère Windows (49152–65535)
- Le client ouvre une nouvelle connexion TCP à chaque commande (pas de connexion persistante côté CLI)
