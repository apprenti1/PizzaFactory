# Pizza Factory — Tests manuels

Tous les exemples se lancent depuis le dossier `bin/x86_64-pc-windows-gnu/`.

---

## 0. Prérequis

```bash
# Tuer toutes les instances en cours avant de commencer
python stop_all.py
```

---

## 1. Noeud unique — ALL CAPS

Le cas le plus simple : un seul noeud qui sait tout faire.

```bash
# Terminal 1 — démarrer le noeud (toutes les capabilities)
./pizza_factory.exe start \
  --host 127.0.0.1:9001 \
  --capabilities MakeDough,AddBase,AddOliveOil,AddGarlic,AddCheese,AddPepperoni,AddMushrooms,AddHam,AddOnion,AddBellPepper,AddChiliFlakes,AddBBQSauce,AddPineapple,AddChicken,AddBasil,AddOregano,Bake \
  --recipes-file recipes.txt
```

```bash
# Terminal 2 — commandes client

# Lister les recettes disponibles (toutes doivent être ✅)
./pizza_factory.exe client --peer 127.0.0.1:9001 list-recipes

# Détail d'une recette
./pizza_factory.exe client --peer 127.0.0.1:9001 get-recipe margherita
./pizza_factory.exe client --peer 127.0.0.1:9001 get-recipe pepperoni

# Commander une pizza (doit réussir)
./pizza_factory.exe client --peer 127.0.0.1:9001 order margherita
./pizza_factory.exe client --peer 127.0.0.1:9001 order pepperoni
./pizza_factory.exe client --peer 127.0.0.1:9001 order veggie
./pizza_factory.exe client --peer 127.0.0.1:9001 order poulet_bbq

# Recette inconnue (doit être déclinée)
./pizza_factory.exe client --peer 127.0.0.1:9001 order inexistante
```

**Résultats attendus :**
- `list-recipes` → 7 recettes avec `✅`
- `get-recipe margherita` → `margherita = MakeDough AddBase AddOliveOil AddCheese AddBasil Bake`
- `order margherita` → `Order receipt …` puis `Order completed successfully`
- `order inexistante` → `Order of 'inexistante' declined`

---

## 2. Noeud unique — capabilities manquantes

Un noeud qui n'a pas toutes les capabilities → certaines recettes sont incomplètes.

```bash
# Terminal 1 — noeud avec seulement CAPS_1
./pizza_factory.exe start \
  --host 127.0.0.1:9002 \
  --capabilities MakeDough,AddBase,AddOliveOil,AddGarlic \
  --recipes-file recipes.txt
```

```bash
# Terminal 2

# list-recipes : recettes avec étapes manquantes doivent afficher ❌
./pizza_factory.exe client --peer 127.0.0.1:9002 list-recipes
# → margherita ❌ (manque AddCheese, AddBasil, Bake)

# order déclinée (capabilities manquantes)
./pizza_factory.exe client --peer 127.0.0.1:9002 order margherita
# → Order of 'margherita' declined
```

---

## 3. Cluster 3 noeuds — routage distribué

Chaque noeud couvre un tiers des capabilities. Les ordres sont routés automatiquement.

```bash
# Démarrer les 3 noeuds (3 terminaux séparés)
./pizza_factory.exe start \
  --host 127.0.0.1:9010 \
  --capabilities MakeDough,AddBase,AddOliveOil,AddGarlic \
  --peer 127.0.0.1:9011 \
  --recipes-file recipes.txt

./pizza_factory.exe start \
  --host 127.0.0.1:9011 \
  --capabilities AddCheese,AddPepperoni,AddMushrooms,AddHam,AddOnion,AddBellPepper \
  --peer 127.0.0.1:9010 \
  --recipes-file recipes.txt

./pizza_factory.exe start \
  --host 127.0.0.1:9012 \
  --capabilities Bake,AddBasil,AddOregano,AddChiliFlakes,AddBBQSauce,AddPineapple,AddChicken \
  --peer 127.0.0.1:9011 \
  --recipes-file recipes.txt
```

```bash
# Attendre ~5s pour que le gossip converge, puis :

# list-recipes depuis n'importe quel noeud → toutes ✅ (réseau complet)
./pizza_factory.exe client --peer 127.0.0.1:9010 list-recipes
./pizza_factory.exe client --peer 127.0.0.1:9011 list-recipes
./pizza_factory.exe client --peer 127.0.0.1:9012 list-recipes

# Order routé à travers les 3 noeuds
./pizza_factory.exe client --peer 127.0.0.1:9010 order margherita
# → Noeud 9010 fait MakeDough+Base+OliveOil, route AddCheese à 9011,
#   9011 route Bake+Basil à 9012, qui livre à 9010

./pizza_factory.exe client --peer 127.0.0.1:9011 order pepperoni
./pizza_factory.exe client --peer 127.0.0.1:9012 order poulet_bbq

# Toutes les recettes depuis chaque noeud
for recipe in margherita pepperoni quatre_fromages hawaienne diavola poulet_bbq veggie; do
  echo "--- $recipe ---"
  ./pizza_factory.exe client --peer 127.0.0.1:9010 order $recipe
done
```

---

## 4. Gossip — découverte des pairs

Test que les noeuds se découvrent via gossip transitif.

```bash
# Noeud A connaît B, B connaît C — A et C ne se connaissent pas directement
./pizza_factory.exe start \
  --host 127.0.0.1:9020 \
  --capabilities MakeDough,AddBase,AddOliveOil,AddGarlic \
  --peer 127.0.0.1:9021 \
  --recipes-file recipes.txt

./pizza_factory.exe start \
  --host 127.0.0.1:9021 \
  --capabilities AddCheese,AddPepperoni,AddMushrooms,AddHam,AddOnion,AddBellPepper \
  --peer 127.0.0.1:9022 \
  --recipes-file recipes.txt

./pizza_factory.exe start \
  --host 127.0.0.1:9022 \
  --capabilities Bake,AddBasil,AddOregano,AddChiliFlakes,AddBBQSauce,AddPineapple,AddChicken \
  --recipes-file recipes.txt
```

```bash
# Attendre ~5s, puis vérifier que 9020 voit les caps de 9022 (via gossip de 9021)
./pizza_factory.exe client --peer 127.0.0.1:9020 list-recipes
# → Toutes les recettes ✅ malgré le manque de lien direct 9020↔9022

./pizza_factory.exe client --peer 127.0.0.1:9020 order margherita
# → Doit réussir grâce au routage transitif
```

---

## 5. Noeud routeur — sans capabilities

Un noeud qui connaît toutes les recettes mais ne sait rien faire lui-même.
Il sert uniquement de point d'entrée et de routeur.

```bash
# Noeud routeur (pas de capabilities, mais connaît ses pairs)
./pizza_factory.exe start \
  --host 127.0.0.1:9030 \
  --peer 127.0.0.1:9031 \
  --recipes-file recipes.txt

# Noeud qui fait tout
./pizza_factory.exe start \
  --host 127.0.0.1:9031 \
  --capabilities MakeDough,AddBase,AddOliveOil,AddGarlic,AddCheese,AddPepperoni,AddMushrooms,AddHam,AddOnion,AddBellPepper,AddChiliFlakes,AddBBQSauce,AddPineapple,AddChicken,AddBasil,AddOregano,Bake \
  --peer 127.0.0.1:9030 \
  --recipes-file recipes.txt
```

```bash
# Après gossip (~5s), commander via le routeur
./pizza_factory.exe client --peer 127.0.0.1:9030 order margherita
# → Le routeur délègue tout à 9031
```

---

## 6. Résistance aux pannes — noeud qui tombe

Test que le réseau gère la disparition d'un noeud.

```bash
# Démarrer 3 noeuds (comme section 3)
./pizza_factory.exe start --host 127.0.0.1:9040 \
  --capabilities MakeDough,AddBase,AddOliveOil,AddGarlic \
  --peer 127.0.0.1:9041 --recipes-file recipes.txt &

./pizza_factory.exe start --host 127.0.0.1:9041 \
  --capabilities AddCheese,AddPepperoni,AddMushrooms,AddHam,AddOnion,AddBellPepper \
  --peer 127.0.0.1:9040 --peer 127.0.0.1:9042 --recipes-file recipes.txt &

./pizza_factory.exe start --host 127.0.0.1:9042 \
  --capabilities Bake,AddBasil,AddOregano,AddChiliFlakes,AddBBQSauce,AddPineapple,AddChicken \
  --peer 127.0.0.1:9041 --recipes-file recipes.txt &

# Attendre gossip
sleep 6

# Vérifier que tout fonctionne
./pizza_factory.exe client --peer 127.0.0.1:9040 order pepperoni

# Tuer le noeud 9042 (Bake)
# → Trouver le PID et le tuer, ou Ctrl+C dans son terminal

# list-recipes doit maintenant montrer ❌ pour les recettes qui nécessitent Bake
# (après le refresh_timeout)
./pizza_factory.exe client --peer 127.0.0.1:9040 list-recipes

# order doit être déclinée
./pizza_factory.exe client --peer 127.0.0.1:9040 order pepperoni
```

---

## 7. TUI — interface interactive

```bash
./pizza_factory.exe start-tui \
  --host 127.0.0.1:9050 \
  --capabilities MakeDough,AddBase,AddOliveOil,AddGarlic,AddCheese,AddPepperoni,AddMushrooms,AddHam,AddOnion,AddBellPepper,AddChiliFlakes,AddBBQSauce,AddPineapple,AddChicken,AddBasil,AddOregano,Bake \
  --recipes-file recipes.txt
# → Ouvre une interface texte interactive dans le terminal
```

---

## 8. list-capabilities — aide mémoire

```bash
./pizza_factory.exe list-capabilities
# Affiche les 17 capabilities disponibles
```

---

## 9. Client Python ↔ Binary

Avec le noeud binary (section 1 démarré), on peut aussi utiliser le client Python :

```bash
# Noeud binary démarré sur 9001 (voir section 1)
python pizza_factory_py.py client --peer 127.0.0.1:9001 list-recipes
python pizza_factory_py.py client --peer 127.0.0.1:9001 order margherita
python pizza_factory_py.py client --peer 127.0.0.1:9001 get-recipe pepperoni
```

---

## 10. Noeud Python avec `--static-peer` → Binary

Un noeud Python connaît le binary comme pair statique et lui route les orders.

```bash
# Terminal 1 — binary avec CAPS_1
./pizza_factory.exe start \
  --host 127.0.0.1:9060 \
  --capabilities MakeDough,AddBase,AddOliveOil,AddGarlic \
  --recipes-file mixed_recipes.txt

# Terminal 2 — Python avec CAPS_2+3, connaît le binary via --static-peer
python pizza_factory_py.py start \
  --host 127.0.0.1:9061 \
  --capabilities AddCheese,AddPepperoni,AddMushrooms,AddHam,AddOnion,AddBellPepper,AddBasil,AddOregano,Bake \
  --recipes-file mixed_recipes.txt \
  --static-peer 127.0.0.1:9060:MakeDough,AddBase,AddOliveOil,AddGarlic
```

```bash
# Terminal 3 — client

# caps1_only : routé entièrement au binary
./pizza_factory.exe client --peer 127.0.0.1:9061 order caps1_only
# → Binary exécute les 4 steps CAPS_1, livre à Python, Python répond

# caps1_only via client Python
python pizza_factory_py.py client --peer 127.0.0.1:9061 order caps1_only

# list-recipes : caps1_only doit être ✅ (binary couvre CAPS_1)
./pizza_factory.exe client --peer 127.0.0.1:9061 list-recipes
```

---

## Rappel des capabilities

| Groupe | Capabilities |
|--------|-------------|
| CAPS_1 | MakeDough, AddBase, AddOliveOil, AddGarlic |
| CAPS_2 | AddCheese, AddPepperoni, AddMushrooms, AddHam, AddOnion, AddBellPepper |
| CAPS_3 | Bake, AddBasil, AddOregano, AddChiliFlakes, AddBBQSauce, AddPineapple, AddChicken |

## Recettes disponibles (recipes.txt)

| Recette | Steps |
|---------|-------|
| margherita | MakeDough AddBase AddOliveOil AddCheese AddBasil Bake |
| pepperoni | MakeDough AddBase AddCheese AddPepperoni Bake |
| quatre_fromages | MakeDough AddBase AddCheese AddGarlic AddOregano Bake |
| hawaienne | MakeDough AddBase AddCheese AddHam AddPineapple Bake |
| diavola | MakeDough AddBase AddCheese AddPepperoni AddChiliFlakes Bake |
| poulet_bbq | MakeDough AddBBQSauce AddCheese AddChicken AddOnion Bake |
| veggie | MakeDough AddBase AddOliveOil AddCheese AddMushrooms AddBellPepper AddOnion AddBasil Bake |

## Nettoyage

```bash
# Tuer tous les noeuds
python stop_all.py
```
