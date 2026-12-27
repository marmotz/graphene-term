# Raccourcis `Cmd` sur macOS

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

Sur macOS, tous les raccourcis passent par `Ctrl`, comme sous Linux
(`docs/en/keybindings.md`). `Cmd+C`, `Cmd+V`, `Cmd+T` ou `Cmd+W` ne font pas ce qu'un
utilisateur de Mac attend.

## Objectif

Des raccourcis par défaut naturels sur macOS. Linux ne change pas.

## Décisions actées

- Sur macOS, les raccourcis `Cmd` **remplacent** les raccourcis `Ctrl` par défaut. Les
  combinaisons `Ctrl` libérées vont au programme du terminal.
- Les raccourcis choisis par l'utilisateur restent prioritaires ; il peut remettre les
  `Ctrl` dans `keybindings.toml`.
- La **convention Mac** (Terminal.app, iTerm2) guide le choix des touches : copier,
  coller, onglets, fermeture, recherche, quitter, réglages (`Cmd+,`), taille du texte.
  Les actions sans équivalent prennent `Cmd+Shift` ou `Cmd+Option`.
- Les champs de texte de Graphene **et** l'éditeur de saisie au prompt suivent le
  comportement Mac : `Cmd+A/C/X/V`, `Cmd+flèches`, `Option+flèches` par mot.
- L'aide, la palette et l'antisèche affichent les symboles Mac (`⌘⇧T`).
- Le menu d'application existant est gardé ; Quitter passe par la confirmation.
- À la souris, `Cmd` remplace `Ctrl` (liens, zoom) ; la sélection en bloc passe sur
  `Option`.
- `Cmd` est accepté dans `keybindings.toml` comme alias de `Super`.

## Hors périmètre

- Pas de barre de menus native.
