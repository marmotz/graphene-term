# Pilotage externe

**Statut** : tâches créées — voir [technical.md](technical.md)

## Contexte

Graphene ne se pilote aujourd'hui que par son interface. Kitty (remote control), WezTerm (CLI et Lua), iTerm2 (API Python) et Ghostty 1.3 (AppleScript) permettent à un script ou à un autre programme d'ouvrir des onglets, de découper des panes, d'envoyer du texte ou de lire le contenu d'un pane.

## Objectif

Permettre de piloter un Graphene en cours d'exécution depuis la ligne de commande ou un script : ouvrir des fenêtres, des onglets et des panes, lancer des commandes, donner le focus, envoyer du texte, lire le contenu, lister l'état, suivre les événements. Le serveur de multiplexage existant est un point d'appui naturel.

## Décisions actées

### Interface

- **Une sous-commande CLI** (`graphene ctl <action>`) est la seule interface publique. Le protocole sous-jacent reste interne et peut évoluer.
- **Sortie lisible par défaut** (arbre fenêtre / onglet / pane pour `list`), **`--json`** pour les scripts (`jq`). Les erreurs ont un message clair et un code de sortie non nul.

### Accès

- **Même utilisateur local, actif par défaut** : tout programme de l'utilisateur peut piloter, comme le serveur de multiplexage aujourd'hui.
- **Un réglage permet de désactiver** le pilotage (`window.remote_control`).

### Actions de la première version

- **Ouvrir et fermer** : fenêtres, onglets, panes (split), avec commande, répertoire et titre ; fermer un pane, un onglet, une fenêtre. La création renvoie l'id de ce qui est créé.
- **Focus** : donner le focus à une fenêtre, un onglet, un pane.
- **Envoyer du texte ou des touches** à un pane.
- **Lister l'état** : fenêtres, onglets, panes avec id, titre, répertoire, commande en cours.
- **Lire le contenu** d'un pane : écran visible, historique complet, ou un bloc de commande (commande, sortie, code de sortie ; le dernier ou un bloc donné). Texte brut par défaut, séquences ANSI en option.
- **Événements** : `graphene ctl watch` écrit un flux d'événements, une ligne par événement (un objet JSON par ligne avec `--json`) : commande terminée (avec son code de sortie), pane, onglet ou fenêtre ouvert ou fermé, focus changé.
- **Layouts et profils** : appliquer un layout, ouvrir un onglet ou un pane avec un profil.

### Ciblage

- **Ids fixes (UUID)** pour chaque fenêtre, onglet et pane, donnés par `list` et renvoyés à la création.
- **Filtres** en plus des ids, par titre, répertoire, commande en cours (style Kitty `--match`).
- **Sans cible** : le pane d'où part la commande (variable d'environnement du pane), sinon le pane actif.

### Cas particuliers

- **Aucune fenêtre ouverte** : une action de création ouvre une nouvelle fenêtre ; les autres échouent avec un message clair.
- **Fenêtres détachées** : visibles dans `list` ; on peut leur envoyer du texte, lire leur contenu, les fermer et les rouvrir à l'écran. Pas de nouvel onglet ni de split tant qu'elles sont détachées.
- **Terminal rapide** : pilotable comme une fenêtre (dans `list`, mêmes actions), plus l'afficher et le masquer.

## Dépend de

- [Layouts et profils](../layouts/overview.md) : livrée avant ; le pilotage inclut dès sa première version l'application d'un layout et l'ouverture avec un profil.
