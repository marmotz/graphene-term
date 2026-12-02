# Layouts et profils

**Statut** : en discussion

## Contexte

Terminator permet de décrire une disposition (onglets, splits, commande lancée dans chaque pane, répertoire de départ) et de l'ouvrir au lancement. iTerm2, Konsole et GNOME Terminal ont des profils : un jeu de réglages nommé (thème, police, shell ou commande de départ, répertoire, variables d'environnement) choisi à l'ouverture d'un onglet. iTerm2 change même de profil automatiquement selon l'hôte, l'utilisateur ou le répertoire courant (un `ssh prod` passe le pane en rouge).

Graphene restaure la dernière session, mais ne permet ni de décrire une disposition de travail réutilisable, ni d'en changer, ni de donner une apparence ou un environnement différent à un pane selon son usage.

## Objectif

Deux notions liées :

- **Profil** : un jeu de réglages nommé appliqué à un pane (thème, police, commande et répertoire de départ, variables d'environnement). On ouvre un onglet ou un pane avec un profil donné.
- **Layout** : une disposition nommée (onglets, splits et leurs proportions) dont chaque pane référence un profil, ou précise sa commande et son répertoire.

L'utilisateur peut :

- ouvrir un layout au lancement de Graphene ;
- en appliquer un à tout moment, une fois Graphene lancé ;
- passer d'un layout à un autre ;
- ouvrir un onglet ou un pane avec un profil.

## Décisions actées

- **Au lancement et à chaud** : un layout peut être choisi à l'ouverture de Graphene comme une fois lancé.
- **Plusieurs layouts** : l'utilisateur peut en définir plusieurs et passer de l'un à l'autre.
- **Profils inclus** : les profils font partie de cette feature ; un layout s'appuie sur eux.

## Questions ouvertes

- Changement automatique de profil selon l'hôte, l'utilisateur ou le répertoire (comme iTerm2) : dans cette feature, ou plus tard ?
- Que deviennent les panes en cours quand on passe d'un layout à un autre ?

## Liens

- [Pilotage externe](../remote-control/overview.md) : idée née de cette feature ; un layout peut être appliqué par le pilotage externe.
- [Blocs et intégration shell via SSH](../ssh-shell-integration/overview.md) : le changement automatique de profil par hôte s'appuie sur la détection de l'hôte distant.
