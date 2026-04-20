# Pizza Factory — Architecture & Fonctionnement complet

Ce document décrit en détail le fonctionnement du système Pizza Factory distribué, aussi bien pour l'implémentation binaire (Rust compilé) que pour l'implémentation Python (`pizza_factory_py.py`). L'objectif est qu'un développeur puisse comprendre et réimplémenter le système from scratch.

---

## 1. C'est quoi ce programme ?

Pizza Factory est un système **distribué de fabrication de pizzas**. C'est un exercice pédagogique sur les systèmes distribués.

Le concept : fabriquer une pizza nécessite plusieurs étapes (`MakeDough`, `AddBase`, `AddCheese`, `Bake`...). Ces étapes sont réparties sur plusieurs **noeuds** (serveurs) du réseau. Un noeud donné ne sait faire que certaines étapes. Pour fabriquer une pizza complète, les noeuds doivent coopérer et se passer le "payload" de l'un à l'autre.

**Exemple concret :**
```
Noeud A (port 9001) : sait faire MakeDough, AddBase
Noeud B (port 9002) : sait faire AddCheese, AddPepperoni
Noeud C (port 9003) : sait faire Bake

Recette pepperoni = MakeDough → AddBase → AddCheese → AddPepperoni → Bake

Un client envoie "order pepperoni" à n'importe quel noeud du réseau.
Ce noeud orchestre : il envoie le payload à A → B → C et retourne
le résultat final au client.
```

---

## 2. Concepts fondamentaux

### 2.1 Noeud (Node)

Un noeud est un serveur TCP. Il écoute sur `host:port`. Il a :

- **Une liste de capabilities** : les étapes qu'il sait exécuter (`MakeDough`, `Bake`, etc.)
- **Une liste de recettes** : les pizzas qu'il connaît (lues depuis un fichier `.txt`)
- **Une table de peers** : les autres noeuds connus dans le réseau (maintenue par gossip)

### 2.2 Capability (Capacité)

Une capability est une action qu'un noeud peut exécuter. Ce sont des strings.

**Les 17 capabilities reconnues par le binary :**
```
MakeDough   AddBase      AddOliveOil  AddGarlic    AddCheese
AddPepperoni AddMushrooms AddHam       AddOnion     AddBellPepper
AddChiliFlakes AddBBQSauce AddPineapple AddChicken  AddBasil
AddOregano  Bake
```

> **Important :** le binary accepte n'importe quel nom en `--capabilities`, mais seules ces 17 ont une implémentation réelle. Une capability inconnue → `Action not found` à l'exécution.

### 2.3 Recette (Recipe)

Une recette est une séquence ordonnée de capabilities. Elle est définie dans un fichier texte :

```
# data/recipes.txt
margherita     = MakeDough AddBase AddOliveOil AddCheese AddBasil Bake
pepperoni      = MakeDough AddBase AddCheese AddPepperoni Bake
quatre_fromages = MakeDough AddBase AddCheese Bake
hawaienne      = MakeDough AddBase AddCheese AddHam AddPineapple Bake
diavola        = MakeDough AddBase AddCheese AddPepperoni AddChiliFlakes Bake
poulet_bbq     = MakeDough AddBBQSauce AddCheese AddChicken Bake
veggie         = MakeDough AddBase AddCheese AddOnion AddBellPepper AddMushrooms Bake
```

**Format :** `nom = Étape1 Étape2 Étape3 ...`

### 2.4 Payload

Le payload est l'objet qui "voyage" de noeud en noeud pendant la fabrication d'une pizza. Il contient :

```json
{
  "order_id":        "uuid-v4",
  "order_timestamp": 1774871561141240,
  "delivery_host":   "127.0.0.1:9001",
  "action_index":    2,
  "action_sequence": [
    {"name": "MakeDough",  "params": {}},
    {"name": "AddBase",    "params": {"base_type": "tomato"}},
    {"name": "AddCheese",  "params": {}},
    {"name": "Bake",       "params": {}}
  ],
  "content": "Dough: ready\n",
  "updates": [
    {"Action": {"action": {"name": "MakeDough", "params": {}}, "timestamp": 1774...}},
    {"Forward": {"from": "127.0.0.1:9001", "to": "127.0.0.1:9002", "timestamp": 1774...}}
  ]
}
```

| Champ | Description |
|-------|-------------|
| `order_id` | UUID unique de la commande |
| `order_timestamp` | Timestamp de création (microsecondes depuis epoch) |
| `delivery_host` | Noeud qui a reçu la commande client — c'est lui qui répondra |
| `action_index` | Index de la prochaine action à exécuter |
| `action_sequence` | Toute la séquence d'actions de la recette |
| `content` | Résultat textuel accumulé au fil des étapes |
| `updates` | Historique des étapes passées (pour traçabilité) |

---

## 3. Architecture réseau

```
┌────────────────────────────────────────────────────────────┐
│                    CLIENT CLI                              │
│  list-recipes / get-recipe / order <pizza>                 │
└──────────────────────────┬─────────────────────────────────┘
                           │ TCP + CBOR
                           ▼
┌──────────────────────────────────────────────────────────┐
│                   NoeUD A (port 9001)                      │
│  capabilities: [MakeDough, AddBase]                       │
│  recipes: {margherita: [...], pepperoni: [...]}           │
│  peers: {9002: {caps: [AddCheese, ...], ...}}            │
└──────┬───────────────────────────────────┬────────────────┘
       │ TCP Announce (gossip)             │ TCP process_payload (routing)
       ▼                                   ▼
┌────────────────┐                ┌────────────────┐
│  NoeUD B :9002  │  ←──gossip──→  │  NoeUD C :9003  │
│  AddCheese,... │                │  Bake,...      │
└────────────────┘                └────────────────┘
```

Tous les échanges (client↔noeud et noeud↔noeud) utilisent le **même protocole TCP+CBOR** sur le même port.

---

## 4. Protocole réseau

### 4.1 Transport et framing

Toutes les communications (client ↔ noeud, noeud ↔ noeud) utilisent **TCP** avec le framing suivant :

```
┌──────────────────────┬───────────────────────────────────┐
│   Length (4 bytes)   │   Payload CBOR (Length bytes)     │
│  Big-endian uint32   │                                   │
└──────────────────────┴───────────────────────────────────┘
```

- Chaque message = 1 envoi `send_frame` + 1 réception `recv_frame`
- Sérialisation : **CBOR** (RFC 7049) — format binaire compact similaire à JSON
- Pas de multiplexage : 1 connexion TCP = 1 échange logique (sauf `order` qui reçoit plusieurs messages)

### 4.2 Tags CBOR spéciaux

Le binary utilise deux tags CBOR non-standard :

| Tag | Type | Exemple |
|-----|------|---------|
| `37` | UUID (string) | `"ff7d7c6a-73fc-4762-adc8-7d671a242e4d"` |
| `260` | Adresse réseau (string) | `"127.0.0.1:9001"` |

> **Piège Python :** le décodeur C du module `cbor2` plante sur ces tags. Il faut forcer le décodeur Python pur :
> ```python
> import cbor2._decoder as _dec
> _dec.semantic_decoders.pop(37, None)
> _dec.semantic_decoders.pop(260, None)
> from cbor2._decoder import CBORDecoder as _PyCBORDecoder
> ```

### 4.3 Messages client → noeud

#### `list_recipes` — Lister les recettes disponibles

**Requête :** une simple string CBOR (pas un map !)
```
CBOR: text("list_recipes")
```

**Réponse :**
```json
{
  "recipe_list_answer": {
    "recipes": {
      "margherita":  {"local": {"missing_actions": []}},
      "pepperoni":   {"local": {"missing_actions": ["MakeDough"]}},
      "hawaienne":   {}
    }
  }
}
```

Interprétation du statut d'une recette :
| Clé `recipes[nom]` | Affichage CLI | Signification |
|--------------------|---------------|---------------|
| `{"local": {"missing_actions": []}}` | ✅ | Toutes les capabilities sont disponibles |
| `{"local": {"missing_actions": ["X"]}}` | ❌ | Capability(ies) manquante(s) dans le réseau |
| `{}` (map vide) | ⚠️ | Recette connue via gossip d'un autre noeud, non locale |

---

#### `get_recipe` — Obtenir la définition d'une recette

**Requête :**
```json
{"get_recipe": {"recipe_name": "margherita"}}
```

**Réponse (trouvée) :**
```json
{"recipe_answer": {"recipe": "margherita = MakeDough AddBase AddCheese Bake"}}
```

**Réponse (inconnue) :**
```json
{"recipe_answer": {"recipe": null}}
```

---

#### `order` — Commander une pizza

**Requête :**
```json
{"order": {"recipe_name": "pepperoni"}}
```

**Réponse 1 — accusé de réception (envoyé immédiatement) :**
```json
{"order_receipt": {"order_id": "<UUID tag 37>"}}
```

**Réponse 2 — commande terminée :**
```json
{
  "completed_order": {
    "recipe_name": "pepperoni",
    "result": "{\"content\": \"Dough: ready\\n\", \"order_id\": ...}"
  }
}
```
> Note : `result` est une **string JSON** encodée dans le CBOR, pas un objet directement.

**Réponse alternative — commande refusée :**
```json
{"order_declined": {"message": "Cannot fulfill 'pepperoni': missing actions ['Bake']"}}
```

---

### 4.4 Messages inter-noeuds

#### `Announce` — Gossip de découverte

Envoyé périodiquement par chaque noeud Python à ses pairs :

```json
{
  "Announce": {
    "node_addr":    "127.0.0.1:9001",
    "capabilities": ["MakeDough", "AddBase"],
    "recipes":      ["margherita", "pepperoni"],
    "peers":        ["127.0.0.1:9002"],
    "version": {
      "counter":    5,
      "generation": 1774871000
    }
  }
}
```

- `node_addr` : adresse encodée avec tag CBOR 260
- `version.generation` : timestamp de démarrage du noeud (permet de détecter un redémarrage)
- `version.counter` : incrémenté à chaque announce (permet de rejeter les announces obsolètes)

**Réponse attendue :** le noeud destinataire répond avec son propre `Announce` (échange bidirectionnel).

> **Différence binary/Python :** le binary utilise le protocole UDP `SpotUdp0` (44 bytes, magic "SpotUdp0") pour son gossip interne entre binaries. Il **rejette** les messages `Announce` TCP sur son port principal. Le gossip Python→binary n'est donc pas possible directement.

---

#### `process_payload` — Routage d'une étape de fabrication

Envoyé quand un noeud doit déléguer l'exécution d'une étape à un autre noeud :

```json
{
  "process_payload": {
    "payload": {
      "order_id":        "<UUID tag 37>",
      "order_timestamp": 1774871561141240,
      "delivery_host":   "127.0.0.1:9001",
      "action_index":    2,
      "action_sequence": [
        {"name": "MakeDough",  "params": {}},
        {"name": "AddBase",    "params": {"base_type": "tomato"}},
        {"name": "AddCheese",  "params": {}},
        {"name": "Bake",       "params": {}}
      ],
      "content":  "Dough: ready\n",
      "updates":  [...]
    }
  }
}
```

Le noeud récepteur exécute l'étape à `action_index`, puis :
- Si l'étape suivante est sur un autre noeud : forward le payload avec `action_index + 1`
- Si c'est la dernière étape : envoie `deliver` au `delivery_host`

**Params requis par le binary pour chaque step (découverts par rétro-ingénierie) :**

| Step | Params | Remarque |
|------|--------|----------|
| `MakeDough` | `{}` | Produit `"Dough: ready\n"` |
| `AddBase` | `{"base_type": "tomato"}` | Remplace content par `"Dough + Base(tomato): ready\n"` |
| `AddOliveOil` | `{}` | Ajoute `"Olive Oil drizzled\n"` |
| `AddGarlic` | `{"cloves": "3"}` | **String**, pas int ! Ajoute `"Garlic cloves x3\n"` |
| `AddCheese` | `{"amount": <string>}` | String requis |
| `Bake` | `{"duration": <string>}` | String requis |
| Autres | `{}` | Params vides acceptés |

> **Comportement binary si params manquants :** rejette le step avec `Missing parameter: X` et n'envoie rien au `delivery_host` (l'ordre reste bloqué).

---

#### `deliver` — Livraison du résultat final

Envoyé par le dernier noeud de la chaîne au `delivery_host` :

**Format binary → Python :**
```json
{
  "deliver": {
    "payload": {
      "order_id":   "<UUID tag 37>",
      "content":    "Dough: ready\n",
      "updates":    [...],
      "action_index": 4,
      "action_sequence": [...]
    },
    "error": null
  }
}
```

**Format Python → Python :**
```json
{
  "deliver": {
    "order_id": "uuid-string",
    "result":   "{\"content\": \"...\", ...}"
  }
}
```

> **Attention :** les deux formats sont différents. Le format binary utilise `"payload"` + `"error"`. Le format Python utilise `"order_id"` + `"result"` (JSON stringifié).

Interprétation du format binary :
- `error != null` → step non disponible, l'ordre échoue
- `error == null` ET `action_index >= len(action_sequence)` → succès complet
- `error == null` ET `action_index < len(action_sequence)` → routing partiel, continuer depuis `action_index`

---

#### `failed_order` — Notification d'échec

```json
{"failed_order": {"order_id": "uuid", "message": "AddCheese not available in network"}}
```

---

## 5. Architecture interne d'un noeud

### 5.1 État partagé

```
PizzaNode
├── host, port                     # adresse d'écoute
├── capabilities: [string]         # ce que ce noeud sait faire
├── recipes: {name: [steps]}       # recettes connues localement
├── _peers: {addr: PeerInfo}       # table de routage du réseau
│   └── PeerInfo
│       ├── capabilities: [string]
│       ├── recipes: [string]
│       ├── version: {counter, generation}
│       ├── last_seen: timestamp   # null = static peer (jamais expiré)
│       ├── _python_node: bool     # supporte le gossip TCP Announce
│       └── _is_static: bool       # binary node, CBORTag requis
├── _pending_orders: {uuid: (Event, [result])}  # ordres en attente de callback
└── _lock: threading.Lock          # protège _peers et _pending_orders
```

### 5.2 Threads actifs

```
main thread     ─── accept loop (TCP server, spawn 1 thread par connexion)
gossip          ─── envoi périodique d'Announce à tous les peers
cleanup         ─── expire les peers inactifs depuis > refresh_timeout
heartbeat       ─── ping léger (~1s) pour détecter les noeuds morts rapidement
handler-N       ─── 1 thread par connexion TCP entrante (éphémère)
order-N         ─── 1 thread par ordre en cours de traitement (éphémère)
```

### 5.3 Cycle de vie d'un ordre (côté noeud récepteur)

```
1. Client envoie  {"order": {"recipe_name": "pepperoni"}}
2. Noeud crée un UUID, un Event, et un holder[]
3. Noeud répond    {"order_receipt": {"order_id": uuid}}
4. Noeud lance     _process_order(payload)  dans un thread
5. _process_order :
   a. Construit l'action_sequence depuis la recette
   b. Pour chaque étape :
      - Si locale    → exécute, incrémente action_index, continue la boucle
      - Si distante  → envoie process_payload au bon noeud, return (attente callback)
   c. Quand deliver reçu → event.set() avec le résultat
6. Noeud attend    event.wait(timeout=30s)
7. Noeud répond au client  {"completed_order": {...}}  ou  {"order_declined": {...}}
```

---

## 6. Gossip — Découverte du réseau

Le gossip permet à chaque noeud de découvrir les autres noeuds et leurs capabilities **sans configuration centralisée**.

### Fonctionnement (Python)

1. Au démarrage, le noeud envoie son `Announce` au(x) peer(s) défini(s) en `--peer`
2. La réponse contient l'`Announce` du peer, qui inclut sa liste de peers connus
3. Ces nouveaux peers sont ajoutés à `_peers` et l'`Announce` leur est envoyé au prochain cycle
4. Répétition toutes les `gossip_interval` secondes (défaut : 1s)

### Propagation épidémique

```
Noeud A connaît B. B connaît C. A ne connaît pas C.
→ A envoie Announce à B
→ B répond avec son Announce (qui contient C dans peers)
→ A ajoute C dans sa table
→ Prochain cycle : A envoie Announce à C directement
→ Convergence en O(log N) rounds
```

### Détection de pannes

- `heartbeat_loop` : tente une connexion TCP à chaque peer toutes les 0.5s
  - Succès → met à jour `last_seen`
  - Échec → ne fait rien (le cleanup s'en chargera)
- `cleanup_loop` : toutes les `refresh_delay` secondes, supprime les peers dont `last_seen` est > `refresh_timeout` (défaut : 5s)
- Les **static peers** (`_is_static: True`) ne sont jamais expirés (`last_seen = None`)

### Différence binary vs Python

| | Binary | Python |
|--|--------|--------|
| Protocole gossip | UDP `SpotUdp0` (44 bytes, magic "SpotUdp0") | TCP Announce (CBOR) |
| Inter-opérabilité | Ne répond pas aux Announce TCP | Ne comprend pas SpotUdp0 |
| Solution mixed | `--static-peer ADDR:PORT:CAP1,CAP2` côté Python | Bypass gossip, routing direct |

---

## 7. Routing d'un ordre

### Algorithme `_cap_map`

Avant chaque routage, le noeud construit une map `capability → adresse` :

```python
caps = {c: self.addr_str for c in self.capabilities}  # capabilities locales
for addr, info in self._peers.items():
    for c in info["capabilities"]:
        if c not in caps:
            caps[c] = addr  # first-come, premier noeud connu gagne
```

> **Note :** pas de load balancing. Si deux noeuds ont la même capability, le premier dans la table de peers est toujours choisi.

### Algorithme de routage

```
Pour chaque étape de action_sequence[action_index:] :
    target = cap_map[step]

    Si target == moi-même :
        Exécuter localement
        Incrémenter action_index
        Continuer la boucle

    Sinon :
        Ajouter {"Forward": {from, to, timestamp}} dans updates
        Mettre à jour payload avec action_index courant
        Envoyer process_payload à target
        RETURN  ← ne pas continuer, attendre le callback deliver

Si toutes les étapes traitées :
    Envoyer deliver au delivery_host
```

### Cas spécial : routing Python → Binary

Le binary attend des `CBORTag` dans les champs `order_id` et `delivery_host` du payload, ainsi que dans les `updates`. Python doit convertir :
- `order_id` : `str` → `cbor2.CBORTag(37, uuid_str)`
- `delivery_host` : `str` → `cbor2.CBORTag(260, addr_str)`
- `updates` : dicts `@@TAGGED@@` → vrais `cbor2.CBORTag`

---

## 8. CLI — Commandes disponibles

### Mode noeud (serveur)

```bash
pizza_factory start \
  --host 127.0.0.1:9001 \
  --capabilities MakeDough AddBase \
  --recipes-file data/recipes.txt \
  --peer 127.0.0.1:9002 \
  --gossip-interval 1s \
  --gossip-rate 1.0 \
  --refresh-delay 1s \
  --refresh-timeout 10s
```

| Option | Défaut | Description |
|--------|--------|-------------|
| `--host` | `127.0.0.1:8000` | Adresse d'écoute |
| `--capabilities` | (vide) | Liste de capabilities, séparées par virgule ou répétées |
| `--recipes-file` | (aucun) | Chemin vers le fichier de recettes |
| `--peer` | (aucun) | Peer(s) de bootstrap, répétable |
| `--gossip-interval` | `2s` | Fréquence d'envoi du gossip |
| `--gossip-rate` | `1.0` | Probabilité d'envoyer le gossip (0.0–1.0) |
| `--refresh-delay` | `1s` | Fréquence du cleanup |
| `--refresh-timeout` | `10s` | Délai avant suppression d'un peer inactif |

**Python uniquement :**
```bash
python pizza_factory_py.py start ... \
  --static-peer 127.0.0.1:9002:MakeDough,AddBase
```
`--static-peer ADDR:PORT:CAP1,CAP2` : déclare un binary comme peer statique (jamais expiré, CBORTag activés).

### Mode client

```bash
# Lister les recettes
pizza_factory client --peer 127.0.0.1:9001 list-recipes

# Obtenir la définition d'une recette
pizza_factory client --peer 127.0.0.1:9001 get-recipe margherita

# Commander une pizza
pizza_factory client --peer 127.0.0.1:9001 order pepperoni

# Lister les capabilities du binary
pizza_factory list-capabilities

# Version
pizza_factory --version
```

### Exemple de sortie `list-recipes`

```
Available recipes:
✅ margherita
❌ pepperoni (missing actions: ["Bake"])
⚠️ hawaienne
```

---

## 9. Exemple complet — Cluster 3 noeuds

```bash
# Terminal 1 — Noeud A : début de la chaîne
pizza_factory start --host 127.0.0.1:9001 \
  --capabilities MakeDough AddBase AddOliveOil AddGarlic \
  --recipes-file data/recipes.txt

# Terminal 2 — Noeud B : toppings
pizza_factory start --host 127.0.0.1:9002 \
  --capabilities AddCheese AddPepperoni AddMushrooms AddHam AddOnion AddBellPepper \
  --recipes-file data/recipes.txt \
  --peer 127.0.0.1:9001

# Terminal 3 — Noeud C : cuisson
pizza_factory start --host 127.0.0.1:9003 \
  --capabilities Bake AddBasil AddOregano AddChiliFlakes AddBBQSauce AddPineapple AddChicken \
  --recipes-file data/recipes.txt \
  --peer 127.0.0.1:9001

# Attendre ~5s que le gossip converge, puis :
pizza_factory client --peer 127.0.0.1:9001 order pepperoni
```

**Flux interne pour `pepperoni = MakeDough AddBase AddCheese AddPepperoni Bake` :**

```
Client           Noeud A (9001)      Noeud B (9002)      Noeud C (9003)
  │                  │                   │                   │
  │─order(pepperoni)→│                   │                   │
  │←order_receipt────│                   │                   │
  │                  │ MakeDough (local) │                   │
  │                  │ AddBase   (local) │                   │
  │                  │──process_payload→ │                   │
  │                  │  idx=2 (AddCheese)│                   │
  │                  │                   │AddCheese  (local) │
  │                  │                   │AddPepperoni(local)│
  │                  │                   │──process_payload→ │
  │                  │                   │  idx=4 (Bake)     │
  │                  │                   │                   │ Bake (local)
  │                  │                   │                   │──deliver→9001
  │←completed_order──│                   │                   │
```

---

## 10. Points d'attention pour la réimplémentation Rust

### Concurrence

L'implémentation Python actuelle utilise :
- 1 thread gossip (boucle périodique)
- 1 thread cleanup (boucle périodique)
- 1 thread heartbeat (boucle périodique)
- N threads handlers (1 par connexion TCP)
- N threads orders (1 par ordre en cours)

**Pour Rust, l'approche recommandée (Tokio) :**
- 1 `tokio::task` gossip
- 1 `tokio::task` cleanup
- 1 accepteur TCP `async` (spawn une task par connexion)
- Les ordres sont naturellement `async` (pas besoin de thread dédié)
- `Arc<RwLock<State>>` ou `Arc<Mutex<State>>` pour l'état partagé

### État partagé — structure suggérée

```rust
struct NodeState {
    capabilities:   Vec<String>,
    recipes:        HashMap<String, Vec<String>>,
    peers:          HashMap<String, PeerInfo>,  // addr -> info
    pending_orders: HashMap<String, oneshot::Sender<OrderResult>>,
}

struct PeerInfo {
    capabilities: Vec<String>,
    recipes:      Vec<String>,
    version:      VersionVector,
    last_seen:    Option<Instant>,
    is_static:    bool,
    is_python:    bool,
}
```

### CLI — Améliorations suggérées

Le binary actuel a une CLI fonctionnelle mais basique. Pour la réimplémentation :
- `clap` avec subcommands `start` / `client`
- Affichage temps réel du gossip (qui est connecté, quelles capabilities)
- Mode `--watch` pour surveiller l'état du réseau
- Output JSON optionnel (`--json`) pour intégration
- Meilleur affichage des erreurs avec codes de sortie appropriés

### Protocole — Pièges connus

1. **CBOR tags 37 et 260** : UUID et adresses sont des strings, pas des bytes. Vérifier que la lib CBOR Rust les gère correctement.
2. **`result` dans `completed_order`** : c'est une **string JSON** dans un message CBOR. Double-sérialisation volontaire.
3. **Format `deliver` binary** : utilise `payload` + `error`, pas `order_id` + `result`.
4. **Params steps** : `AddGarlic` attend `cloves` comme string `"3"` pas entier `3`.
5. **`list_recipes`** : la requête est une string CBOR nue, pas un map `{"list_recipes": {}}`.
6. **Ports 1042/1043** : interceptés par certains AV/drivers sur Windows, à éviter dans les tests.
