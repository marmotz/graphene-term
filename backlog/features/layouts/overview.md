# Layouts et profils

**Statut** : tâches créées — voir [technical.md](technical.md)

## Contexte

Terminator permet de décrire une disposition (onglets, splits, commande lancée dans chaque pane, répertoire de départ) et de l'ouvrir au lancement. iTerm2, Konsole et GNOME Terminal ont des profils : un jeu de réglages nommé (thème, police, shell ou commande de départ, répertoire, variables d'environnement) choisi à l'ouverture d'un onglet. iTerm2 change même de profil automatiquement selon l'hôte, l'utilisateur ou le répertoire courant (un `ssh prod` passe le pane en rouge).

Graphene restaure la dernière session, mais ne permet ni de décrire une disposition de travail réutilisable, ni d'en changer, ni de donner une apparence ou un environnement différent à un pane selon son usage.

## Objectif

Deux notions liées :

- **Profil** : un jeu de réglages nommé appliqué à un pane. On ouvre un onglet ou un pane avec un profil donné, et un profil peut s'appliquer tout seul selon ce qui se passe dans le pane.
- **Layout** : une disposition nommée (onglets, splits et leurs proportions) dont chaque pane référence un profil, ou précise sa commande et son répertoire.

L'utilisateur peut :

- ouvrir un layout au lancement de Graphene, ou à tout moment une fois lancé ;
- passer d'un layout à un autre ;
- ouvrir un onglet ou un pane avec un profil ;
- voir un pane changer d'apparence tout seul selon l'hôte, l'utilisateur, le répertoire ou la commande en cours.

## Décisions actées

### Profils

- **Contenu** : commande et répertoire de départ, variables d'environnement, thème, police.
- **Stockage** : un fichier par profil dans `~/.config/graphene/profiles`.
- **Profil par défaut** : un réglage désigne le profil des panes ouverts sans profil explicite ; sans lui, la configuration globale s'applique.

### Layouts

- **Stockage** : un fichier par layout dans `~/.config/graphene/layouts`.
- **Création** : trois voies, toutes supportées :
  - capturer la session courante (« Enregistrer comme layout ») ;
  - écrire le fichier à la main ;
  - un éditeur de layouts et de profils dans les réglages.
- **Plusieurs layouts** : l'utilisateur en définit plusieurs et passe de l'un à l'autre.
- **Appliquer un layout à chaud** : il s'ouvre en nouveaux onglets, à côté de l'existant ; rien n'est fermé, aucun processus n'est perdu.

### Lancement

- **Priorité** : l'option de ligne de commande (`--layout <nom>`) gagne toujours.
- **Sinon**, un réglage « au démarrage » choisit entre : restaurer la dernière session, ouvrir le layout par défaut, ou afficher un sélecteur de layouts.

### Accès une fois Graphene lancé

- Palette de commandes (« Ouvrir le layout X », « Nouvel onglet avec le profil Y »).
- Menu ou bouton d'ajout d'onglet, qui liste profils et layouts.
- Raccourcis assignables à un layout ou à un profil.

### Changement automatique de profil

- **Inclus dans cette feature.**
- **Déclencheurs** : hôte distant, utilisateur, répertoire courant, commande en cours.
- **Portée** : sur un pane déjà lancé, seule l'apparence change (thème, police) ; commande, répertoire et variables d'environnement ne s'appliquent pas à un processus en cours.
- **Retour** : quand la condition cesse, le pane revient à son profil d'origine.
- **Plusieurs règles qui correspondent** : l'utilisateur ordonne ses règles. Elles se cumulent dans l'ordre : chaque réglage posé par une règle est verrouillé, une règle suivante ne peut pas le changer mais peut en poser d'autres. Ex. la première passe le fond en rouge, la deuxième agrandit la police : les deux s'appliquent.

## Dépend de

- [Blocs et intégration shell via SSH](../ssh-shell-integration/overview.md) : le déclencheur « hôte distant » (et utilisateur, répertoire, commande dans une session SSH) s'appuie sur la détection de ce qui se passe sur l'hôte distant.

## Ordre des features

- [Pilotage externe](../remote-control/overview.md) dépend de cette feature : elle est livrée avant, et le pilotage externe permet dès sa première version d'appliquer un layout et d'ouvrir un onglet ou un pane avec un profil.
