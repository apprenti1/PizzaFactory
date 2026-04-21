retroingénieurie

tout d'abord présenter l'enregistrement wireshark pour le protocole udp.
udp && ip.addr == 127.0.0.1

experimentation avec la tramme:
a1 68 41 6e 6e 6f 75 6e 63 65 a5 69 6e 6f 64 65 5f 61 64 64 72 d9 01 04 6e 31 32 37 2e 30 2e 30 2e 31 3a 39 30 30 31 6c 63 61 70 61 62 69 6c 69 74 69 65 73 81 69 4d 61 6b 65 44 6f 75 67 68 67 72 65 63 69 70 65 73 80 65 70 65 65 72 73 81 d9 01 04 6e 31 32 37 2e 30 2e 30 2e 31 3a 39 30 30 32 67 76 65 72 73 69 6f 6e a2 67 63 6f 75 6e 74 65 72 01 6a 67 65 6e 65 72 61 74 69 6f 6e 1a 69 e2 08 bd

https://msgpack.solder.party
https://cbor.me
on avais un indice sur le readme du projet

prend moins de place A5 sur un octets pour un ensemble de 5 elements plutot que {} sur deux octets, pour tout les elements de structure c'est 2 fois moins lourd que du json

https://youtu.be/5UA9UWWAagc
puis basé sur une vidéo youtube pour la présentation de clap et la structure du cli

réalisation d'un mappage du cli du binary avec des -h :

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

presentation du code permettant de refaire le cli
./src/main.rs

l'initialisation asynchrone dans le projet 

l'initialisation de clap qui va parser tout le cli et permettre la orte d'entrée au commandes et flags cli
variable result qui recupere le result ou l'erreur pour l'afficher si il y a erreur
on regarde si la commande entrée match avec un pattern, si c'est le cas on execute sa fonction cli

pour le TUI
executé dans une tache synchrone pour etre au meme etat que la configuration du terminal
on active le mode raw pour avoir un controle complet dessus
on instancie la structure app qui stocke l'état de l'ui, menu, valeurs etc etc
puis on appelle drawmenu en fonction de app
le event poll verrifie si il y a un event avec un timout de 100
si l'event est un event clavier et une pression de touche on envoi le k.code au bon menu / screen




montrer 