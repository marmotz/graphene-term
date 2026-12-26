<!-- backlog-sync 2026-12-26T15:01Z — GENERATED, do not hand-edit. Regenerate: skill backlog-sync -->

# Backlog

## Bugs

### Message d'erreur faux quand un tableau de tables est attendu ·  [overview](bugs/config-array-error-message/overview.md)

_terminé, voir [technical.md](bugs/config-array-error-message/technical.md)_ — 1/1 tasks done

| Done | Issue                                                       | Title                                                             | Blocked by |
|------|-------------------------------------------------------------|-------------------------------------------------------------------|------------|
| [x]  | [#541](https://github.com/marmotz/graphene-term/issues/541) | Error message asks for a table where a list of tables is expected | —          |

### Graphene ne s'identifie pas complètement auprès du bureau et des programmes ·  [overview](bugs/desktop-identity/overview.md)

_terminé, voir [technical.md](bugs/desktop-identity/technical.md)_ — 3/3 tasks done

| Done | Issue                                                       | Title                                 | Blocked by |
|------|-------------------------------------------------------------|---------------------------------------|------------|
| [x]  | [#543](https://github.com/marmotz/graphene-term/issues/543) | Set the window app_id and X11 class   | —          |
| [x]  | [#544](https://github.com/marmotz/graphene-term/issues/544) | Set TERM_PROGRAM_VERSION for programs | —          |
| [x]  | [#545](https://github.com/marmotz/graphene-term/issues/545) | Answer the XTVERSION query            | #544       |

### Un fichier déposé sur la fenêtre est ignoré ·  [overview](bugs/file-drop-path/overview.md)

_tâches créées, voir [technical.md](bugs/file-drop-path/technical.md)_ — 1/2 tasks done

| Done | Issue                                                       | Title                                             | Blocked by |
|------|-------------------------------------------------------------|---------------------------------------------------|------------|
| [x]  | [#546](https://github.com/marmotz/graphene-term/issues/546) | Insert the path of a file dropped on the terminal | —          |
| [ ]  | [#547](https://github.com/marmotz/graphene-term/issues/547) | Receive dropped files under Wayland               | #546       |

### Un texte collé peut exécuter une commande sans `Entrée` ·  [overview](bugs/paste-control-characters/overview.md)

_tâches créées, voir [technical.md](bugs/paste-control-characters/technical.md)_ — 0/2 tasks done

| Done | Issue                                                       | Title                                                 | Blocked by |
|------|-------------------------------------------------------------|-------------------------------------------------------|------------|
| [ ]  | [#558](https://github.com/marmotz/graphene-term/issues/558) | Strip control characters from pasted text             | —          |
| [ ]  | [#559](https://github.com/marmotz/graphene-term/issues/559) | Show a toast when characters are removed from a paste | #558       |

### README périmé et sans image ·  [overview](bugs/readme-outdated/overview.md)

_tâches créées, voir [technical.md](bugs/readme-outdated/technical.md)_ — 1/4 tasks done

| Done | Issue                                                       | Title                                                          | Blocked by |
|------|-------------------------------------------------------------|----------------------------------------------------------------|------------|
| [x]  | [#554](https://github.com/marmotz/graphene-term/issues/554) | Script that captures the README screenshots                    | —          |
| [ ]  | [#555](https://github.com/marmotz/graphene-term/issues/555) | Capture the screenshots during the release                     | #554       |
| [ ]  | [#556](https://github.com/marmotz/graphene-term/issues/556) | Show the light and dark screenshots in the READMEs             | #554       |
| [ ]  | [#557](https://github.com/marmotz/graphene-term/issues/557) | Refresh the README comparison and drop the performance figures | —          |

### Les raccourcis d'onglets ne marchent pas dans l'onglet Réglages ·  [overview](bugs/settings-tab-shortcuts/overview.md)

_tâches créées, voir [technical.md](bugs/settings-tab-shortcuts/technical.md)_ — 0/2 tasks done

| Done | Issue                                                       | Title                                                                           | Blocked by |
|------|-------------------------------------------------------------|---------------------------------------------------------------------------------|------------|
| [ ]  | [#548](https://github.com/marmotz/graphene-term/issues/548) | Tab shortcuts do nothing in the Settings tab                                    | —          |
| [ ]  | [#549](https://github.com/marmotz/graphene-term/issues/549) | Command palette actions opened from the Settings tab act on the hidden terminal | #548       |

### Jetons propres à chaque connexion SSH ·  [overview](bugs/ssh-connection-tokens/overview.md)

_tâches créées, voir [technical.md](bugs/ssh-connection-tokens/technical.md)_ — 0/4 tasks done

| Done | Issue                                                       | Title                                        | Blocked by |
|------|-------------------------------------------------------------|----------------------------------------------|------------|
| [ ]  | [#550](https://github.com/marmotz/graphene-term/issues/550) | Give each SSH connection its own token       | —          |
| [ ]  | [#551](https://github.com/marmotz/graphene-term/issues/551) | Keep SSH connections across a reattach       | #550       |
| [ ]  | [#552](https://github.com/marmotz/graphene-term/issues/552) | Show which host asks for the SSH mode        | #550       |
| [ ]  | [#553](https://github.com/marmotz/graphene-term/issues/553) | Treat the block running ssh as remote output | #550       |

### Des tests zsh dépendent de l'environnement ·  [overview](bugs/zsh-tests-environment/overview.md)

_tâches créées, voir [technical.md](bugs/zsh-tests-environment/technical.md)_ — 0/1 tasks done

| Done | Issue                                                       | Title                                                                    | Blocked by |
|------|-------------------------------------------------------------|--------------------------------------------------------------------------|------------|
| [ ]  | [#542](https://github.com/marmotz/graphene-term/issues/542) | test(shell-integration): make shell tests independent of user and locale | —          |
