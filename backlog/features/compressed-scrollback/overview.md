# Historique plus long et compressé

**Statut** : à concevoir

## Contexte

`scrollback.lines` est plafonné à 100 000 lignes par panneau (`src/config/mod.rs:93`), et
les blocs finis restent en mémoire sans compression. Ghostty 1.4 compresse le sien
([notes de version](https://ghostty.org/docs/install/release-notes/1-4-0)).

## Objectif

Garder beaucoup plus d'historique pour moins de mémoire.

## Propositions (à valider)

- Compresser les blocs finis et sortis de l'écran, les décompresser à l'affichage, à la
  recherche et à la copie.
- Relever ou retirer le plafond, avec une limite exprimée en mémoire.
- Mesurer d'abord, avec [startup-and-memory](../startup-and-memory/overview.md).

## Questions ouvertes

- Quelle latence est acceptable quand on remonte vite dans l'historique ?
- Le journal du processus de fond doit-il suivre la même limite ?

## Dépend de

[startup-and-memory](../startup-and-memory/overview.md) : ses mesures viennent d'abord.
