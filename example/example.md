https://cbor.me


● Filtre Wireshark :  udp || tcp.port == 9001 || tcp.port == 9002 || tcp.port == 9003
  Commandes dans l'ordre :

1. Lancer Wireshark avec le filtre ci-dessus sur l'interface Loopback
2. Nœud 1 :
   cargo run -- start --host 127.0.0.1:9001 --capabilities MakeDough --recipes-file ./example/recipes.txt
3. Nœud 2 :
   cargo run -- start --host 127.0.0.1:9002 --capabilities AddBase --peer 127.0.0.1:9001
4. Nœud 3 :
   cargo run -- start --host 127.0.0.1:9003 --capabilities Bake --peer 127.0.0.1:9001
5. Attendre 5 secondes
6. Client — list-recipes :
   cargo run -- client --peer 127.0.0.1:9001 list-recipes
7. Client — order :
   cargo run -- client --peer 127.0.0.1:9001 order margherita



● Filtre Wireshark :  udp || tcp.port == 9001 || tcp.port == 9002 || tcp.port == 9003 || tcp.port == 9004 || tcp.port == 9005
Commandes dans l'ordre :
    1. Lancer Wireshark sur l'interface Loopback avec le filtre ci-dessus                                                                                    2. Nœud Rust 1 :                                                                                                                                         cargo run -- start --host 127.0.0.1:9001 --capabilities MakeDough --recipes-file ../data/recipes.txt  3. Nœud Rust 2 :
  cargo run -- start --host 127.0.0.1:9002 --capabilities AddBase --peer 127.0.0.1:9001

4. Nœud Rust 3 :
   cargo run -- start --host 127.0.0.1:9003 --capabilities Bake --peer 127.0.0.1:9001
5. Nœud binary 1 :
   ../bin/x86_64-pc-windows-gnu/pizza_factory.exe start --host 127.0.0.1:9004 --capabilities AddCheese --peer 127.0.0.1:9001
6. Nœud binary 2 :
   ../bin/x86_64-pc-windows-gnu/pizza_factory.exe start --host 127.0.0.1:9005 --capabilities AddPepperoni --peer 127.0.0.1:9004
7. Attendre 5 secondes
8. Client Rust :
   cargo run -- client --peer 127.0.0.1:9001 list-recipes
9. Client binary :
   ../bin/x86_64-pc-windows-gnu/pizza_factory.exe client --peer 127.0.0.1:9001 order margherita
10. Attendre 3 secondes, arrêter la capture et exporter en JSON




● Terminal 1 — Nœud 1 (MakeDough + recettes) :
  cd C:/Users/elias/Desktop/rust/rust/PizzaFactory
  ./target/debug/PizzaFactory.exe start --host 127.0.0.1:9001 --capabilities MakeDough --recipes-file example/recipes.txt
  Terminal 2 — Nœud 2 (AddBase) :
  cd C:/Users/elias/Desktop/rust/rust/PizzaFactory
  ./target/debug/PizzaFactory.exe start --host 127.0.0.1:9002 --capabilities AddBase --peer 127.0.0.1:9001

  Terminal 3 — Nœud 3 (reste des caps pour margherita) :
  cd C:/Users/elias/Desktop/rust/rust/PizzaFactory
  ./target/debug/PizzaFactory.exe start --host 127.0.0.1:9003 --capabilities AddOliveOil,AddCheese,AddBasil,Bake --peer 127.0.0.1:9001

  Attendre 3-4 secondes que le gossip s'établisse, puis Terminal 4 — Client :

  cd C:/Users/elias/Desktop/rust/rust/PizzaFactory

  # Vérifier que 9001 voit tous les peers et que margherita est couverte
  ./target/debug/PizzaFactory.exe client --peer 127.0.0.1:9001 list-recipes

  # Passer une commande — doit traverser les 3 noeuds
  ./target/debug/PizzaFactory.exe client --peer 127.0.0.1:9001 order margherita

  Ce qu'on attend :
  - list-recipes → ✅ margherita (et ❌ pour les autres qui manquent des caps)
  - order margherita → les updates montrent Forward de 9001→9002→9003 et Order completed successfully

※ recap: Réimplémentation Rust du binary Pizza Factory, gossip UDP CBOR Announce/Ping/Pong terminé et testé. Prochaine étape : valider avec de vrais noeuds binaires mélangés aux noeuds Rust.