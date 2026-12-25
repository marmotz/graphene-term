<!-- backlog-sync 2026-12-24T19:05Z — GENERATED, do not hand-edit. Regenerate: skill backlog-sync -->

# Backlog

## Pilotage externe ·  [overview](features/remote-control/overview.md)

_terminé — voir [technical.md](features/remote-control/technical.md)_ — 9/9 tasks done

| Done | Issue                                                       | Title                                                                         | Blocked by             |
|------|-------------------------------------------------------------|-------------------------------------------------------------------------------|------------------------|
| [x]  | [#416](https://github.com/marmotz/graphene-term/issues/416) | Pilotage : identifiants UUID des fenêtres, onglets et panes                   | —                      |
| [x]  | [#417](https://github.com/marmotz/graphene-term/issues/417) | Pilotage : graphene ctl, canal de pilotage du serveur, list et ciblage        | #416                   |
| [x]  | [#418](https://github.com/marmotz/graphene-term/issues/418) | Pilotage : ouvrir, fermer, focus et envoi de texte dans une fenêtre attachée  | #417                   |
| [x]  | [#419](https://github.com/marmotz/graphene-term/issues/419) | Pilotage : nouvelle fenêtre et démarrage du serveur par graphene ctl          | #418                   |
| [x]  | [#420](https://github.com/marmotz/graphene-term/issues/420) | Pilotage : lire l'écran, l'historique et les blocs d'un pane attaché          | #417                   |
| [x]  | [#421](https://github.com/marmotz/graphene-term/issues/421) | Pilotage : fenêtres détachées (rejeu headless, texte, fermeture, réouverture) | #418, #420             |
| [x]  | [#422](https://github.com/marmotz/graphene-term/issues/422) | Pilotage : flux d'événements graphene ctl watch                               | #417                   |
| [x]  | [#423](https://github.com/marmotz/graphene-term/issues/423) | Pilotage : terminal rapide (list, show, hide)                                 | #418                   |
| [x]  | [#424](https://github.com/marmotz/graphene-term/issues/424) | Pilotage : layouts et profils (--profile, --layout, open-layout)              | #418, #419, #382, #384 |

## Intégration tmux -CC ·  [overview](features/tmux-control-mode/overview.md)

_terminé — voir [technical.md](features/tmux-control-mode/technical.md)_ — 5/5 tasks done

| Done | Issue                                                       | Title                                                            | Blocked by |
|------|-------------------------------------------------------------|------------------------------------------------------------------|------------|
| [x]  | [#425](https://github.com/marmotz/graphene-term/issues/425) | tmux -CC : protocole, layout et commandes (modules purs)         | —          |
| [x]  | [#426](https://github.com/marmotz/graphene-term/issues/426) | tmux -CC : détection, passerelle et pane de contrôle             | #425       |
| [x]  | [#427](https://github.com/marmotz/graphene-term/issues/427) | tmux -CC : onglets et panes tmux (affichage, saisie, historique) | #426       |
| [x]  | [#428](https://github.com/marmotz/graphene-term/issues/428) | tmux -CC : actions sur tmux depuis Graphene                      | #427       |
| [x]  | [#429](https://github.com/marmotz/graphene-term/issues/429) | tmux -CC : détachement, rattachement et persistance              | #427       |

## Assistant IA optionnel ·  [overview](features/ai-assistant/overview.md)

_tâches créées — voir [technical.md](features/ai-assistant/technical.md)_ — 10/11 tasks done

| Done | Issue                                                       | Title                                                       | Blocked by                   |
|------|-------------------------------------------------------------|-------------------------------------------------------------|------------------------------|
| [x]  | [#342](https://github.com/marmotz/graphene-term/issues/342) | feat(assistant): build the request context and mask secrets | #341                         |
| [x]  | [#343](https://github.com/marmotz/graphene-term/issues/343) | feat(config): add the assistant and its providers           | —                            |
| [x]  | [#344](https://github.com/marmotz/graphene-term/issues/344) | feat(platform): store secrets in the system keychain        | —                            |
| [x]  | [#345](https://github.com/marmotz/graphene-term/issues/345) | feat(assistant): call OpenAI-compatible and Anthropic APIs  | #342, #343, #344             |
| [ ]  | [#346](https://github.com/marmotz/graphene-term/issues/346) | feat(assistant): answer with Claude Code                    | #345                         |
| [x]  | [#347](https://github.com/marmotz/graphene-term/issues/347) | feat(assistant): answer with Codex                          | #346                         |
| [x]  | [#349](https://github.com/marmotz/graphene-term/issues/349) | feat(assistant): add the side panel                         | #342, #345, #399             |
| [x]  | [#350](https://github.com/marmotz/graphene-term/issues/350) | feat(assistant): insert suggested commands at the prompt    | #349                         |
| [x]  | [#351](https://github.com/marmotz/graphene-term/issues/351) | feat(assistant): explain and fix a command from its block   | #349, #341                   |
| [x]  | [#352](https://github.com/marmotz/graphene-term/issues/352) | feat(settings): configure the assistant                     | #343, #344, #346, #347, #399 |
| [x]  | [#348](https://github.com/marmotz/graphene-term/issues/348) | refactor(settings): share the egui drawing with other views | —                            |

## Fournisseurs d'IA personnalisés  ·  [overview](features/ai-custom-providers/overview.md)

_tâches créées — voir [technical.md](features/ai-custom-providers/technical.md)_ — 0/4 tasks done

| Done | Issue | Title | Blocked by |
|------|-------|-------|------------|
| [ ]  | [#528](https://github.com/marmotz/graphene-term/issues/528) | feat(assistant): choose how the API key is sent | #352 |
| [ ]  | [#529](https://github.com/marmotz/graphene-term/issues/529) | feat(assistant): send custom HTTP headers | #528 |
| [ ]  | [#530](https://github.com/marmotz/graphene-term/issues/530) | feat(assistant): keep secret HTTP headers in the keychain | #529 |
| [ ]  | [#531](https://github.com/marmotz/graphene-term/issues/531) | feat(settings): load the models of a provider | #530 |

## Réorganisation des paramètres  ·  [overview](features/settings-reorganization/overview.md)

_terminé, voir [technical.md](features/settings-reorganization/technical.md)_ — 5/5 tasks done

| Done | Issue | Title | Blocked by |
|------|-------|-------|------------|
| [x]  | [#520](https://github.com/marmotz/graphene-term/issues/520) | feat(settings): group the sidebar sections | — |
| [x]  | [#521](https://github.com/marmotz/graphene-term/issues/521) | feat(settings): search settings and hide unmatched sections | #520 |
| [x]  | [#522](https://github.com/marmotz/graphene-term/issues/522) | feat(settings): highlight matching settings in the page | #521 |
| [x]  | [#523](https://github.com/marmotz/graphene-term/issues/523) | feat(settings): search keyboard actions and modes | #522 |
| [x]  | [#524](https://github.com/marmotz/graphene-term/issues/524) | feat(settings): search custom blocks and user entries | #522 |
