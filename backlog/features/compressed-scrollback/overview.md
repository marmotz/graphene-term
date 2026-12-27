# Historique plus long et compressé

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

`scrollback.lines` est plafonné à 100 000 lignes par panneau, et les blocs finis restent en
mémoire sans compression. Ghostty 1.4 compresse le sien
([notes de version](https://ghostty.org/docs/install/release-notes/1-4-0)).

## Objectif

Garder beaucoup plus d'historique pour moins de mémoire.

## Décisions actées

- La limite devient un **budget mémoire par panneau**, à la place d'un nombre de lignes.
- `scrollback.lines` est **retiré** : une ancienne configuration reste acceptée, avec un
  avertissement, et la clé est ignorée.
- La valeur par défaut est fixée après les mesures, avec au moins autant d'historique
  qu'aujourd'hui pour pas plus de mémoire.
- Les blocs avec signet gardent un **budget à part**, égal à celui des autres.
- L'historique reste **entièrement en mémoire**, rien n'est écrit sur disque.
- Seuls les **blocs finis** sont compressés dans un premier temps. La commande en cours
  reste non compressée, bornée par le budget du panneau.
- Après avoir détaché puis repris une fenêtre, on **retrouve tout l'historique** : le
  journal du processus de fond suit la nouvelle limite, au lieu de son plafond de 64 Mo.
- Le journal est compressé et a son **budget à part**, égal à celui du panneau.
- La reprise affiche **le récent d'abord** : la fenêtre est utilisable pendant que les
  anciens blocs arrivent.
- Le **défilement** dans l'historique compressé ne montre aucune saccade perceptible. La
  recherche dans tout l'historique peut prendre un instant, avec une indication de
  progression.

## Limite connue

Sans intégration du shell (ou dans une session `ssh` sans elle), la session est un seul
bloc en cours : elle ne profite pas de la compression.

## Dépend de

[startup-and-memory](../startup-and-memory/overview.md) : ses mesures viennent d'abord.
