# Relancer un bloc

**Statut** : à concevoir

## Contexte

Relancer une commande passée demande de la retrouver dans l'historique du shell. La relancer
à chaque modification d'un fichier demande un outil à part (`watch`, `entr`).

## Objectif

Relancer une commande depuis son bloc, une fois ou en continu.

## Propositions (à valider)

- « Relancer » dans le menu, la palette et les boutons de
  [block-header-details](../block-header-details/overview.md) : seulement au prompt, en
  gardant ce qui y est tapé.
- Proposer de revenir au dossier d'origine s'il a changé.
- « Relancer à chaque changement » : surveille des fichiers du projet, avec un indicateur
  visible et un arrêt simple.

## Dépend de

- [block-header-details](../block-header-details/overview.md) : la barre d'en-tête qui
  accueillera le bouton « Relancer ».

## Questions ouvertes

- Une relance en continu remplace-t-elle la sortie du bloc, ou en crée-t-elle un nouveau ?
- Quels fichiers surveiller par défaut : ceux suivis par git ?
