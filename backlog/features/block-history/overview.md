# Historique de blocs persistant

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

Les blocs vivent avec leur panneau : une fois l'onglet fermé, la sortie d'une commande est
perdue. L'historique du shell ne garde que la commande.

C'est la meilleure piste pour démarquer Graphene : elle prolonge les blocs, que peu de
terminaux ont.

## Objectif

Retrouver une commande, sa sortie, son dossier et son hôte des semaines plus tard.

## Décisions actées

### Activation et stockage

- Désactivé par défaut : rien n'est écrit sur disque sans un choix explicite (réglage,
  palette).
- Stockage local et cherchable : commande, sortie entière, code, durée, date, dossier,
  hôte.
- Limites par défaut en taille totale et en âge (ordre de grandeur : 500 Mo, 90 jours),
  réglables. Les blocs les plus anciens sont effacés en premier.

### Protection des secrets

- Base chiffrée, clé dans le trousseau du système.
- Sans trousseau, la fonction refuse de s'activer et l'explique. Rien n'est jamais écrit en
  clair.
- Exclusions par commande, dossier ou hôte.
- Masquage des jetons et mots de passe reconnus avant écriture (détection non exhaustive,
  à dire à l'utilisateur).
- Mode privé : un onglet ou un panneau dont rien n'est enregistré.

### Sessions SSH

- Seuls les blocs locaux sont enregistrés par défaut. Les hôtes distants s'ajoutent un à un.

### Recherche

- Une fenêtre dédiée, ouverte depuis la palette ou un raccourci : liste, aperçu de la
  sortie, filtres (en échec, dossier, hôte, période).
- Actions sur un résultat : copier (commande, sortie ou les deux), réinsérer la commande au
  prompt sans l'exécuter, effacer (un bloc, une période, tout), exporter avec l'export de
  blocs existant.

- Les commandes terminées pendant qu'aucune fenêtre n'est attachée sont enregistrées à la
  réouverture.

## À traiter avec cette feature

- **Historique d'un onglet ou d'un panneau rouvert.** La réouverture
  ([window-tab-management](../window-tab-management/overview.md)) rend aujourd'hui des shells
  neufs, sans la sortie précédente. Retour d'essai : sans elle, la réouverture perd beaucoup
  de son intérêt. À concevoir ici : réafficher cette sortie à la réouverture, et décider ce
  que cela donne quand l'historique est désactivé (le défaut).

## Dépend de

[block-header-details](../block-header-details/overview.md) : l'heure de lancement des
commandes.

## Hors périmètre (première version)

- Recherche en ligne de commande.
- Recherche dans la palette.

## Features qui en dépendent

- [block-diff](../block-diff/overview.md) : il compare aussi les exécutions des sessions
  passées.
