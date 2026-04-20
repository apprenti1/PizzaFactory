# Projet : Chaîne de Production de Pizzas Distribuée 🍕

## 📝 Historique des changements

* `Sat Jan 04 2026`: Version initiale du sujet.

## 🧩 1. Contexte et Objectifs

Bienvenue dans le projet fil rouge du module "Rust, programmation système et réseau". Vous allez participer à la
construction d'un système distribué simulant une chaîne de production industrielle de pizzas.

### Le concept de chaîne distribuée

Dans ce système, la production n'est pas centralisée. Elle repose sur une multitude d'**agents** spécialisés :

* **Spécialisation** : Chaque agent ne possède qu'un sous-ensemble de capacités (par exemple, un agent sait "pétrir", un
  autre sait "garnir", et un troisième sait "cuire"). Aucun agent ne sait tout faire tout seul.
* **Collaboration** : Pour réaliser une recette complète, les agents doivent s'échanger le produit en cours de
  fabrication. Si un agent reçoit une commande pour une étape qu'il ne sait pas réaliser, il doit trouver un pair
  capable de le faire et lui transmettre le travail.
* **Le Produit** : Le "produit" qui circule sur le réseau est une simple **chaîne de caractères (String)** décrivant
  l'état actuel de la pizza. Chaque agent, lorsqu'il effectue une action, modifie ce texte (par exemple en ajoutant des
  ingrédients ou en changeant l'état de cuisson). Le format final du texte est libre, tant qu'il reflète les
  transformations successives.

Votre but est de créer un **agent** compatible avec cet écosystème, capable de s'insérer dans la chaîne et de collaborer
avec les autres (y compris le binaire de référence fourni).

Cependant, il y a un défi de taille : **le protocole de communication n'est pas documenté**. Vous devrez le découvrir
par vous-même en observant les échanges réseau du binaire principal qui vous sera fourni.

## 🔍 2. Travail à réaliser

Votre mission se décompose en plusieurs étapes :

1. **Reverse-engineering du protocole** : Utilisez des outils comme `tcpdump` ou `Wireshark` pour analyser les paquets
   échangés entre le binaire fourni et le réseau. Vous devrez identifier les formats de messages, les ports utilisés et
   la logique d'interaction. (Voir [TOOLS.md](TOOLS.md) pour plus d'infos sur ces outils).
2. **Spécification du protocole** : Rédigez une documentation précise du protocole (formats, séquences d'échanges, types
   de transport).
3. **Implémentation d'un agent compatible** : Développez en Rust un agent capable de s'intégrer parfaitement au réseau
   existant, d'annoncer ses capacités, de recevoir des tâches et de les transmettre au besoin. (
   Voir [USAGE.md](USAGE.md) pour apprendre à utiliser le binaire fourni).
4. **Implémentation d'un client compatible** : Développez un client capable de passer des commandes au réseau.

## 🛠 3. Contraintes Techniques

### Langage et Bibliothèques

* **Langage** : Rust (édition 2021 ou 2024).
* **Bibliothèque standard** : Vous devez privilégier la `std`.
* **Concurrence** : Seuls les **threads classiques** (`std::thread`) et les primitives de synchronisation de la `std` (
  `Arc`, `Mutex`, `RwLock`, `mpsc`, etc.) sont autorisés.
* **Async/Tokio** : L'usage de `tokio` ou de toute autre runtime async est **interdit** pour votre implémentation.
* **Packages (crates) autorisés** :
    * `clap` (parsing d'arguments CLI)
    * `rand` (nombres aléatoires)
    * `serde` (sérialisation)
    * `ciborium` (format binaire CBOR)
    * `uuid` (identifiants uniques)
    * Tout autre package doit faire l'objet d'une demande spécifique préalable.

## 🤝 4. Modalités de réalisation

* **Groupes** : Le projet doit être traité par groupe de 3 ou 4 personnes.
* **Livraison** :
    * Le code doit être remis sous Git (GitHub ou GitLab).
    * Une archive déposée dans MyGES (faisant foi en cas de litige) avec un lien vers le dépôt Git.
    * L'accès au dépôt Git doit être donné à l'enseignant dès le début du projet.
* **Compatibilité** : Le code doit être fonctionnel sous Linux, macOS et Windows.
* **Standards** :
    * Le code devra suivre les règles de codage définies par `rustfmt`.
    * Le code devra être documenté avec `rustdoc`.
* **Modularité** : Le code doit être organisé de manière modulaire (découpage en crates ou modules) pour séparer les
  responsabilités (client, agent, protocole commun).

## 🦀 5. Concepts Rust et structures utiles

Ce projet est une excellente occasion de mettre en pratique les concepts fondamentaux de Rust et d'utiliser les
structures de la bibliothèque standard (`std`).

### Concepts clés

* **Ownership et Borrowing** : Gestion rigoureuse de la mémoire sans garbage collector.
* **Types de données (Structs & Enums)** : Modélisation des messages du protocole (utilisation intensive des enums pour
  le dispatch).
* **Traits** : Définition de comportements communs pour la sérialisation ou la manipulation d'objets.
* **Gestion des erreurs** : Utilisation systématique de `Result` et `Option` avec l'opérateur `?`.
* **Pattern Matching** : Traitement des messages réseau et de la logique métier.
* **Programmation multi-threadée** : Gestion de la concurrence réelle via des **threads classiques** (sans `async`/
  `await`).
* **Sérialisation / Désérialisation** : Transformation des données pour le transport réseau (CBOR, JSON) avec `serde`.
* **Architecture P2P** : Gestion d'un réseau décentralisé et découverte dynamique de pairs.
* **Communication réseau bas niveau (TCP/UDP)** : Envoi de message.
* **Parsing de langages dédiés (DSL)**

### Structures `std` recommandées

* **Concurrence et Synchronisation** :
    * `std::thread` : Pour lancer les boucles de réception, d'émission et de traitement.
    * `std::sync::Arc` : Pour partager l'état du noeud entre plusieurs threads.
    * `std::sync::Mutex` ou `std::sync::RwLock` : Pour protéger l'accès aux données partagées en écriture/lecture.
    * `std::sync::mpsc::channel` : Pour la communication entre threads.
* **Communication Réseau** :
    * `std::net::TcpListener` / `std::net::TcpStream` : Pour les échanges de production fiables.
    * `std::net::UdpSocket` : Pour les messages de découverte et de Gossip (Ping/Pong).
    * `std::net::SocketAddr` : Pour manipuler les adresses réseau (IP et port).
* **Collections et Temps** :
    * `std::collections::HashMap` : pour former des dictionnaires.
    * `std::vec::Vec` : Pour les listes dynamiques (capacités, messages en attente).
    * `std::time::Duration` / `std::time::Instant` : Pour la gestion des cycles de gossip et des timeouts.

### Traits et Types à implémenter ou à considérer

En complément des structures `std`, voici des traits et types qu'il est fortement recommandé d'utiliser ou d'implémenter
pour structurer votre code :

* **Traits Standard (Dérivation et Implémentation)** :
    * `Clone` : Indispensable pour dupliquer des données lors du passage entre threads.
    * `Debug` : Pour faciliter le debugging via le logging ou les tests.
    * `Default` : Pour initialiser vos structures avec des valeurs par défaut cohérentes.
    * `Serialize` / `Deserialize` (via `serde`) : Obligatoire pour transformer vos objets en octets (CBOR/JSON) pour le
      réseau.
    * `PartialEq` / `Eq` : Utile pour comparer des versions de pairs ou des capacités.
    * `Display` : Pour formater proprement vos logs ou affichages utilisateurs.

* **Traits de Conversion** :
    * `std::str::FromStr` : Idéal pour transformer une chaîne de caractères (ex: une action du DSL ou une adresse IP) en
      un type structuré.
    * `std::convert::From` / `Into` : Pour convertir proprement vos messages internes vers les formats réseau et
      inversement.

* **Types Métiers à considérer** :
    * **Enums de Messages** : Créez une `enum` regroupant tous les types de messages possibles de votre protocole. C'est
      le coeur de votre logique de dispatch (via `match`).
    * **Trait Action** : Vous pourriez définir un trait `Action` avec une méthode `execute` que chaque capacité
      implémenterait.
    * **Struct Pizza / Payload** : Plutôt que de manipuler une `String` brute partout, encapsulez-la dans une structure
      qui pourrait aussi porter des métadonnées (ID de commande, état actuel).
    * **State / AgentContext** : Une structure centrale regroupant les capacités, la table des pairs et les canaux de
      communication, partagée entre les threads via un `Arc`.

## 🍕 6. Les Recettes et la DSL

Les pizzas sont décrites via un langage spécifique (Domain Specific Language). Voici un exemple de syntaxe que vous
rencontrerez :

```
Margherita =
    MakeDough
    -> AddBase(base_type=tomato)
    -> [AddCheese(amount=2), AddBasil(leaves=3)]
    -> Bake(duration=5)
    -> AddOliveOil
```

**Syntaxe :**

* `->` : Indique une séquence d'actions.
* `[ActionA, ActionB]` : Indique que des actions peuvent être réalisées dans n'importe quel ordre.
* `Action(param=value)` : Appel d'une action avec des paramètres.
* `Action^n` : Répétition d'une action n fois.

## 💡 7. Indices et Pistes de recherche

Pour vous aider dans votre reverse-engineering, voici quelques pistes :

* **UDP** : Il semble y avoir des messages de découverte et de présence envoyés en UDP. Cherchez du côté du protocole
  **Gossip** (ou protocole épidémique).
* **TCP** : Les commandes de production et les transferts de données lourds utilisent probablement TCP pour la
  fiabilité.
* **Gossip** : C'est un mécanisme où chaque noeud échange ses connaissances avec quelques voisins choisis aléatoirement,
  permettant une propagation rapide de l'information dans tout le réseau sans serveur central.
* **Références** : Vous pouvez consulter des ressources sur les "Gossip Protocols" ou "Epidemic Algorithms" pour
  comprendre la philosophie de l'échange d'informations.

## 📦 8. Livrables

Le résultat attendu est un dépôt Git contenant :

1. Le code source de votre agent et de votre client Rust.
2. Un code **testé** (unitaires et intégration) et **commenté**.
3. La **spécification précise du protocole** (dans le rapport).
4. Un **rapport au format Markdown** (`README.md`) mettant en évidence :
    * Votre organisation du travail en tant qu'équipe.
    * Votre démarche d'élaboration des différents composants (notamment la partie reverse-engineering).
    * Les spécificités de votre projet.
    * Vos éventuels bonus.
    * Je veux en particulier y voir vos décisions d'architecture et aussi les chemins que vous avez pris pour avancer
      même ceux qui n'ont pas abouti (et les enseignements que vous en avez tirés).
5. Des **preuves de reverse-engineering** permettant de justifier votre spécification, par exemple :
    * Une ou plusieurs captures `pcap` / `pcapng` (gossip + TCP), idéalement minimales, avec la commande de capture.
    * Pour chaque type de message identifié : au moins une frame annotée (octets/CBOR → champs).
    * Un ou plusieurs schémas/diagrammes de séquence des échanges observés (découverte/join, commande/order).

## ⚖️ 9. Évaluation et IA

### Critères d'évaluation

Le jour de la soutenance orale, vous serez évalués sur :

* **Le respect des consignes** et des contraintes techniques.
* **La fiabilité** et le respect du protocole entre les clients et agents.
* **Le respect des idiomes Rust** (gestion des erreurs, ownership, etc.).
* **L'organisation et la lisibilité** du code.
* **La qualité des preuves de reverse-engineering** (traçabilité : captures, annotations, hypothèses, validations).
* **Les contributions individuelles** : l'identité de chacun **doit** apparaître clairement dans l'historique des
  commits (même si vous faites du Pair programming).
* **La soutenance** : une démonstration et un petit développement à faire en live sur votre code.

### Barème (Règlement ESGI)

* **16 à 20** : Objectifs dépassés (qualité exceptionnelle, bonus pertinents).
* **13 à 15** : Ensemble des objectifs atteints.
* **10 à 12** : Objectifs globalement atteints avec des écarts mineurs.
* **5 à 9** : Écarts majeurs par rapport aux objectifs.
* **0 à 4** : Écarts critiques par rapport aux objectifs.

### Niveau minimal (MVP) pour 10/20

Le niveau minimal fonctionnel définit la note de **10/20**. Il correspond à une démonstration reproductible où :

* Votre **agent** interopère avec le **binaire fourni** (au moins 2 noeuds au total) et participe à la découverte/annonce
  du réseau.
* Une **commande** déclenchée par votre **client** aboutit à une **pizza livrée**, en impliquant au moins une étape
  exécutée par votre agent et au moins une étape exécutée par le binaire fourni.
* Vous fournissez les commandes de lancement (et idéalement un court script) permettant de rejouer la démo.

### Usage de l'IA

L'usage des outils d'IA est autorisé pour vous assister. Cependant, lors de la soutenance, vous devrez être capable
d'expliquer **n'importe quelle section de code** sur simple demande. Une incapacité à expliquer votre code sera
lourdement sanctionnée.

## 🎁 10. Bonus possibles

* Réaliser une interface graphique ou un dashboard (TUI/GUI) pour suivre l'état de la chaîne de production.
* Ajouter une intégration continue (CI) pour tester votre code automatiquement.
* Gestion avancée des erreurs réseau (reconnexion, timeouts dynamiques).
* Optimisation du routage (choisir l'agent le moins chargé).
* Réduire au maximum les `unwrap()`, `expect()` et les variables mutables (`mut`) ou les clones (`clone()`).

## 📋 11. Organisation suggérée des tâches

Pour mener à bien ce projet en équipe, voici une proposition de découpage des tâches. Certaines peuvent être réalisées
en parallèle, tandis que d'autres présentent des dépendances fortes.

### Phase 1 : Exploration (Séquentielle)

* **Reverse-Engineering** : Analyse des trames avec Wireshark/tcpdump. Identification des types de messages et de la
  sérialisation (CBOR).
* **Brouillon de Spécification** : Rédaction initiale du document de protocole décrivant les échanges identifiés.

### Phase 2 : Socle Technique (Parallélisable)

* **Modélisation des données** : Création des `struct` et `enum` pour les messages, implémentation de `serde`.
* **Infrastructure Réseau** : Mise en place des outils de lecture/écriture de trames (Framing) sur TCP et UDP.
* **Parseur de recettes** : Implémentation du parsing du DSL pour transformer les recettes en structures de données.

### Phase 3 : Développement des Services (Parallélisable)

* **Service Gossip** : Implémentation de la découverte UDP, gestion de la présence (Ping/Pong) et propagation des
  versions.
* **Moteur de Production** : Serveur TCP gérant les commandes de pizzas, le transfert vers les pairs et l'exécution des
  actions.
* **Client CLI** : Outil pour passer des commandes et interroger l'état du réseau (doit être capable de communiquer avec
  l'agent de référence fourni).

### Phase 4 : Consolidation et Finalisation

* **Tests d'Intégration** : Scénarios complexes (plusieurs agents, redémarrages, coupures réseau).
* **Documentation et Rapport** : Finalisation de la spécification du protocole et du rapport de projet.

### Tableau de parallélisation

| Tâche               | Dépendance                | Parallèle possible ?           |
|:--------------------|:--------------------------|:-------------------------------|
| Reverse-Engineering | -                         | Non (Fondation)                |
| Spec Protocole      | Reverse-Engineering       | Limité                         |
| Modèles de données  | Spec Protocole            | Oui                            |
| Parseur de recettes | -                         | Oui                            |
| Service Gossip      | Modèles de données        | Oui (avec Production)          |
| Service Production  | Modèles / Parseur         | Oui (avec Gossip)              |
| Client CLI          | Modèles de données        | Oui                            |
| Tests & Qualité     | au fil des développements | Oui (dont peer testing/review) |

---
*Bonne chance pour la mise en place de votre usine à pizzas !* 🍕
