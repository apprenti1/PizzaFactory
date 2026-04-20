# Capabilities — Comportement du binary

## TL;DR

Les noms de capabilities sont **libres**, mais les **implémentations sont hardcodées** dans le binary.

---

## Ce que `--capabilities` fait vraiment

Le flag `--capabilities` est une simple liste de strings pour le **routage et le gossip**. Le binary ne valide pas les noms contre une liste prédéfinie au démarrage :

```sh
# Accepté sans erreur
./pizza_factory.exe start --host 127.0.0.1:9000 --capabilities AddSauce WhateverYouWant
```

Le noeud va :
- Démarrer normalement
- Annoncer `AddSauce` via gossip aux autres noeuds
- Router les ordres qui nécessitent `AddSauce` vers ce noeud

---

## Ce qui se passe à l'exécution

Quand le noeud reçoit un `process_payload` pour exécuter `AddSauce`, il cherche l'implémentation interne et ne la trouve pas :

```
WARN  node: TCP client handler error  error=Action not found
```

L'ordre échoue. Les params custom (`{"sauce_type": "samourai"}`) ne changent rien — l'erreur est en amont.

---

## Les 17 capabilities hardcodées

Ce sont les seules qui s'exécutent réellement dans le binary :

| Capability | Params requis | Contenu produit |
|------------|---------------|-----------------|
| `MakeDough` | `{}` | `Dough: ready\n` |
| `AddBase` | `{"base_type": "tomato"}` | `Dough + Base(tomato): ready\n` |
| `AddOliveOil` | `{}` | `Olive Oil drizzled\n` |
| `AddGarlic` | `{"cloves": "3"}` (string, pas int) | `Garlic cloves x3\n` |
| `AddCheese` | `{"amount": <string>}` | — |
| `AddPepperoni` | — | — |
| `AddMushrooms` | — | — |
| `AddHam` | — | — |
| `AddOnion` | — | — |
| `AddBellPepper` | — | — |
| `AddChiliFlakes` | — | — |
| `AddBBQSauce` | — | — |
| `AddPineapple` | — | — |
| `AddChicken` | — | — |
| `AddBasil` | — | — |
| `AddOregano` | — | — |
| `Bake` | `{"duration": <string>}` | — |

> Note : si un param requis est manquant, le binary rejette le step avec `Missing parameter: X` et n'envoie rien au `delivery_host`.

---

## Tableau récapitulatif

| Scénario | Résultat |
|----------|----------|
| `--capabilities AddSauce` (démarrage) | ✅ accepté |
| Recette contenant `AddSauce` comme step | ✅ connue, routée vers le bon noeud |
| Exécution effective du step `AddSauce` | ❌ `Action not found` |
| Params custom `{"sauce_type": "samourai"}` | ❌ même erreur, ignorés |
| Capability connue avec params manquants | ❌ `Missing parameter: X` |

---

## Ajouter une vraie capability custom

**Option 1 — `pizza_factory_py.py`** (recommandé) :

Ajouter dans `DEFAULT_STEP_PARAMS` et `_execute_action` :

```python
DEFAULT_STEP_PARAMS = {
    ...
    "AddSauce": {"sauce_type": "samourai"},
}

async def _execute_action(self, name, params, payload):
    ...
    elif name == "AddSauce":
        sauce = params.get("sauce_type", "unknown")
        payload["content"] += f"Sauce {sauce} added\n"
```

**Option 2 — Modifier le source Rust** (nécessite recompiler).
