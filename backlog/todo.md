<!-- backlog-sync 2026-12-23T20:24Z — GENERATED, do not hand-edit. Regenerate: skill backlog-sync -->

# Backlog

## Signets sur des blocs ·  [overview](features/block-bookmarks/overview.md)

_terminé — voir [technical.md](features/block-bookmarks/technical.md)_ — 5/5 tasks done

| Done | Issue                                                       | Title                                                            | Blocked by       |
|------|-------------------------------------------------------------|------------------------------------------------------------------|------------------|
| [x]  | [#366](https://github.com/marmotz/graphene-term/issues/366) | feat(timeline): keep bookmarked blocks out of the scrollback cap | —                |
| [x]  | [#367](https://github.com/marmotz/graphene-term/issues/367) | feat(blocks): bookmark blocks and move between them              | #366             |
| [x]  | [#368](https://github.com/marmotz/graphene-term/issues/368) | feat(blocks): name a bookmark                                    | #367             |
| [x]  | [#369](https://github.com/marmotz/graphene-term/issues/369) | feat(mux): keep protected ranges in the pane journal             | —                |
| [x]  | [#370](https://github.com/marmotz/graphene-term/issues/370) | feat(mux): bring bookmarks back with a window                    | #366, #367, #369 |

## Export et partage d'un bloc ·  [overview](features/block-export-share/overview.md)

_terminé — voir [technical.md](features/block-export-share/technical.md)_ — 6/6 tasks done

| Done | Issue                                                       | Title                                                    | Blocked by             |
|------|-------------------------------------------------------------|----------------------------------------------------------|------------------------|
| [x]  | [#353](https://github.com/marmotz/graphene-term/issues/353) | feat(shell): keep how long each command ran              | —                      |
| [x]  | [#354](https://github.com/marmotz/graphene-term/issues/354) | feat(blocks): select several blocks                      | —                      |
| [x]  | [#355](https://github.com/marmotz/graphene-term/issues/355) | feat(export): render blocks as Markdown, HTML and ANSI   | #353                   |
| [x]  | [#356](https://github.com/marmotz/graphene-term/issues/356) | feat(export): render blocks as a PNG image               | #355                   |
| [x]  | [#357](https://github.com/marmotz/graphene-term/issues/357) | feat(export): export blocks from a window with a preview | #354, #355, #356, #399 |
| [x]  | [#358](https://github.com/marmotz/graphene-term/issues/358) | feat(export): save exported blocks to a file             | #357                   |

## Vue structurée d'une sortie ·  [overview](features/structured-output/overview.md)

_tâches créées — voir [technical.md](features/structured-output/technical.md)_ — 0/7 tasks done

| Done | Issue                                                       | Title                                                                       | Blocked by |
|------|-------------------------------------------------------------|-----------------------------------------------------------------------------|------------|
| [ ]  | [#443](https://github.com/marmotz/graphene-term/issues/443) | feat(blocks): detect and parse structured output                            | —          |
| [ ]  | [#444](https://github.com/marmotz/graphene-term/issues/444) | feat(blocks): convert structured data to CSV, JSON, YAML, TOML and Markdown | #443       |
| [ ]  | [#445](https://github.com/marmotz/graphene-term/issues/445) | feat(blocks): detect the format of shown blocks off the UI thread           | #443       |
| [ ]  | [#446](https://github.com/marmotz/graphene-term/issues/446) | feat(blocks): show a structured view of a block output                      | #445       |
| [ ]  | [#447](https://github.com/marmotz/graphene-term/issues/447) | feat(blocks): fold, sort and filter in the structured view                  | #446       |
| [ ]  | [#448](https://github.com/marmotz/graphene-term/issues/448) | feat(blocks): copy and export from the structured view                      | #444, #447 |
| [ ]  | [#449](https://github.com/marmotz/graphene-term/issues/449) | feat(blocks): structured view of a running command                          | #446       |

## Triggers sur regex ·  [overview](features/regex-triggers/overview.md)

_tâches créées — voir [technical.md](features/regex-triggers/technical.md)_ — 0/7 tasks done

| Done | Issue                                                       | Title                                                             | Blocked by       |
|------|-------------------------------------------------------------|-------------------------------------------------------------------|------------------|
| [ ]  | [#430](https://github.com/marmotz/graphene-term/issues/430) | feat(triggers): read triggers.toml and the built-in triggers      | —                |
| [ ]  | [#433](https://github.com/marmotz/graphene-term/issues/433) | feat(triggers): highlight trigger matches in command output       | #430             |
| [ ]  | [#434](https://github.com/marmotz/graphene-term/issues/434) | feat(triggers): notify when a command's output matches a trigger  | #430             |
| [ ]  | [#435](https://github.com/marmotz/graphene-term/issues/435) | feat(triggers): bookmark the block whose output matches a trigger | #434, #366, #367 |
| [ ]  | [#438](https://github.com/marmotz/graphene-term/issues/438) | feat(settings): triggers section to turn the built-in triggers on | #430             |
| [ ]  | [#440](https://github.com/marmotz/graphene-term/issues/440) | feat(settings): trigger editor with a live preview                | #438             |
| [ ]  | [#442](https://github.com/marmotz/graphene-term/issues/442) | feat(triggers): create a trigger from the selection               | #440             |

## Raccourcis modaux et enchaînés ·  [overview](features/modal-keybindings/overview.md)

_tâches créées — voir [technical.md](features/modal-keybindings/technical.md)_ — 0/7 tasks done

| Done | Issue                                                       | Title                                                                     | Blocked by |
|------|-------------------------------------------------------------|---------------------------------------------------------------------------|------------|
| [ ]  | [#388](https://github.com/marmotz/graphene-term/issues/388) | feat(keybindings): add line scrolling and tab moving actions              | —          |
| [ ]  | [#389](https://github.com/marmotz/graphene-term/issues/389) | feat(keybindings): parse shortcut sequences and modes in keybindings.toml | #388       |
| [ ]  | [#390](https://github.com/marmotz/graphene-term/issues/390) | feat(keybindings): route shortcut sequences and modes in the window       | #389       |
| [ ]  | [#391](https://github.com/marmotz/graphene-term/issues/391) | feat(keybindings): show the active mode and the next keys                 | #390       |
| [ ]  | [#392](https://github.com/marmotz/graphene-term/issues/392) | feat(palette): list the modes in the command palette                      | #390       |
| [ ]  | [#393](https://github.com/marmotz/graphene-term/issues/393) | feat(settings): capture shortcut sequences                                | #389       |
| [ ]  | [#394](https://github.com/marmotz/graphene-term/issues/394) | feat(settings): manage the modes                                          | #393       |

## Pilotage externe ·  [overview](features/remote-control/overview.md)

_tâches créées — voir [technical.md](features/remote-control/technical.md)_ — 0/9 tasks done

| Done | Issue                                                       | Title                                                                         | Blocked by             |
|------|-------------------------------------------------------------|-------------------------------------------------------------------------------|------------------------|
| [ ]  | [#416](https://github.com/marmotz/graphene-term/issues/416) | Pilotage : identifiants UUID des fenêtres, onglets et panes                   | —                      |
| [ ]  | [#417](https://github.com/marmotz/graphene-term/issues/417) | Pilotage : graphene ctl, canal de pilotage du serveur, list et ciblage        | #416                   |
| [ ]  | [#418](https://github.com/marmotz/graphene-term/issues/418) | Pilotage : ouvrir, fermer, focus et envoi de texte dans une fenêtre attachée  | #417                   |
| [ ]  | [#419](https://github.com/marmotz/graphene-term/issues/419) | Pilotage : nouvelle fenêtre et démarrage du serveur par graphene ctl          | #418                   |
| [ ]  | [#420](https://github.com/marmotz/graphene-term/issues/420) | Pilotage : lire l'écran, l'historique et les blocs d'un pane attaché          | #417                   |
| [ ]  | [#421](https://github.com/marmotz/graphene-term/issues/421) | Pilotage : fenêtres détachées (rejeu headless, texte, fermeture, réouverture) | #418, #420             |
| [ ]  | [#422](https://github.com/marmotz/graphene-term/issues/422) | Pilotage : flux d'événements graphene ctl watch                               | #417                   |
| [ ]  | [#423](https://github.com/marmotz/graphene-term/issues/423) | Pilotage : terminal rapide (list, show, hide)                                 | #418                   |
| [ ]  | [#424](https://github.com/marmotz/graphene-term/issues/424) | Pilotage : layouts et profils (--profile, --layout, open-layout)              | #418, #419, #382, #384 |

## Intégration tmux -CC ·  [overview](features/tmux-control-mode/overview.md)

_tâches créées — voir [technical.md](features/tmux-control-mode/technical.md)_ — 0/5 tasks done

| Done | Issue                                                       | Title                                                            | Blocked by |
|------|-------------------------------------------------------------|------------------------------------------------------------------|------------|
| [ ]  | [#425](https://github.com/marmotz/graphene-term/issues/425) | tmux -CC : protocole, layout et commandes (modules purs)         | —          |
| [ ]  | [#426](https://github.com/marmotz/graphene-term/issues/426) | tmux -CC : détection, passerelle et pane de contrôle             | #425       |
| [ ]  | [#427](https://github.com/marmotz/graphene-term/issues/427) | tmux -CC : onglets et panes tmux (affichage, saisie, historique) | #426       |
| [ ]  | [#428](https://github.com/marmotz/graphene-term/issues/428) | tmux -CC : actions sur tmux depuis Graphene                      | #427       |
| [ ]  | [#429](https://github.com/marmotz/graphene-term/issues/429) | tmux -CC : détachement, rattachement et persistance              | #427       |

## Assistant IA optionnel ·  [overview](features/ai-assistant/overview.md)

_tâches créées — voir [technical.md](features/ai-assistant/technical.md)_ — 1/11 tasks done

| Done | Issue                                                       | Title                                                       | Blocked by                   |
|------|-------------------------------------------------------------|-------------------------------------------------------------|------------------------------|
| [ ]  | [#342](https://github.com/marmotz/graphene-term/issues/342) | feat(assistant): build the request context and mask secrets | #341                         |
| [ ]  | [#343](https://github.com/marmotz/graphene-term/issues/343) | feat(config): add the assistant and its providers           | —                            |
| [ ]  | [#344](https://github.com/marmotz/graphene-term/issues/344) | feat(platform): store secrets in the system keychain        | —                            |
| [ ]  | [#345](https://github.com/marmotz/graphene-term/issues/345) | feat(assistant): call OpenAI-compatible and Anthropic APIs  | #342, #343, #344             |
| [ ]  | [#346](https://github.com/marmotz/graphene-term/issues/346) | feat(assistant): answer with Claude Code                    | #345                         |
| [ ]  | [#347](https://github.com/marmotz/graphene-term/issues/347) | feat(assistant): answer with Codex                          | #346                         |
| [ ]  | [#349](https://github.com/marmotz/graphene-term/issues/349) | feat(assistant): add the side panel                         | #342, #345, #399             |
| [ ]  | [#350](https://github.com/marmotz/graphene-term/issues/350) | feat(assistant): insert suggested commands at the prompt    | #349                         |
| [ ]  | [#351](https://github.com/marmotz/graphene-term/issues/351) | feat(assistant): explain and fix a command from its block   | #349, #341                   |
| [ ]  | [#352](https://github.com/marmotz/graphene-term/issues/352) | feat(settings): configure the assistant                     | #343, #344, #346, #347, #399 |
| [x]  | [#348](https://github.com/marmotz/graphene-term/issues/348) | refactor(settings): share the egui drawing with other views | —                            |

## Bugs

### Impossible de se déplacer dans le texte saisi dans la palette  ·  [overview](bugs/palette-input-navigation/overview.md)

_tâches créées — voir [technical.md](bugs/palette-input-navigation/technical.md)_ — 2/4 tasks done

| Done | Issue | Title | Blocked by |
|------|-------|-------|------------|
| [x]  | [#509](https://github.com/marmotz/graphene-term/issues/509) | fix(ui): move and select in the command palette and name box fields | — |
| [x]  | [#510](https://github.com/marmotz/graphene-term/issues/510) | fix(search): select by part, move by word and copy in the search field | #509 |
| [ ]  | [#511](https://github.com/marmotz/graphene-term/issues/511) | fix(snippets): use the shared line editor for snippet values | #509 |
| [ ]  | [#512](https://github.com/marmotz/graphene-term/issues/512) | fix(ui): place the caret with a click in one line fields | #509, #510, #511 |
