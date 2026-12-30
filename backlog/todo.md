<!-- backlog-sync 2026-12-30T16:08Z — GENERATED, do not hand-edit. Regenerate: skill backlog-sync -->

# Backlog

## Écritures de droite à gauche ·  [overview](features/bidi-text/overview.md)

_tâches créées, voir [technical.md](features/bidi-text/technical.md)_ — 0/6 tasks done

| Done | Issue                                                       | Title                                             | Blocked by |
|------|-------------------------------------------------------------|---------------------------------------------------|------------|
| [ ]  | [#713](https://github.com/marmotz/graphene-term/issues/713) | feat: draw combining marks in the grid            | —          |
| [ ]  | [#714](https://github.com/marmotz/graphene-term/issues/714) | feat: add the pure bidirectional layout module    | —          |
| [ ]  | [#716](https://github.com/marmotz/graphene-term/issues/716) | feat: display right-to-left text in logical order | #714       |
| [ ]  | [#718](https://github.com/marmotz/graphene-term/issues/718) | feat: map the mouse to right-to-left text         | #716       |
| [ ]  | [#719](https://github.com/marmotz/graphene-term/issues/719) | feat: let programs control the text direction     | #716, #718 |
| [ ]  | [#720](https://github.com/marmotz/graphene-term/issues/720) | feat: join Arabic letters                         | #713, #716 |

## Comparer deux blocs ·  [overview](features/block-diff/overview.md)

_tâches créées, voir [technical.md](features/block-diff/technical.md)_ — 0/7 tasks done

| Done | Issue                                                       | Title                                                                   | Blocked by       |
|------|-------------------------------------------------------------|-------------------------------------------------------------------------|------------------|
| [ ]  | [#721](https://github.com/marmotz/graphene-term/issues/721) | Add the block comparison engine                                         | —                |
| [ ]  | [#722](https://github.com/marmotz/graphene-term/issues/722) | Compare two selected blocks in a comparison tab                         | #721, #595       |
| [ ]  | [#723](https://github.com/marmotz/graphene-term/issues/723) | Side-by-side view, swap and difference navigation in the comparison tab | #722             |
| [ ]  | [#724](https://github.com/marmotz/graphene-term/issues/724) | Ignore dates, durations and identifiers in a block comparison           | #722             |
| [ ]  | [#725](https://github.com/marmotz/graphene-term/issues/725) | Copy a block comparison as a unified diff                               | #722             |
| [ ]  | [#726](https://github.com/marmotz/graphene-term/issues/726) | Compare a block with its previous run or with a marked block            | #722             |
| [ ]  | [#727](https://github.com/marmotz/graphene-term/issues/727) | Compare blocks with runs from the block history                         | #726, #627, #641 |

## Relancer un bloc ·  [overview](features/block-rerun/overview.md)

_tâches créées, voir [technical.md](features/block-rerun/technical.md)_ — 0/4 tasks done

| Done | Issue                                                       | Title                                               | Blocked by |
|------|-------------------------------------------------------------|-----------------------------------------------------|------------|
| [ ]  | [#684](https://github.com/marmotz/graphene-term/issues/684) | Rerun a block from its menu, palette and header bar | #599       |
| [ ]  | [#685](https://github.com/marmotz/graphene-term/issues/685) | Rerun a block in its original directory             | #684       |
| [ ]  | [#686](https://github.com/marmotz/graphene-term/issues/686) | Rerun a block on each file change                   | #685, #593 |
| [ ]  | [#687](https://github.com/marmotz/graphene-term/issues/687) | Keep a single block while rerunning on file changes | #686       |

## Réglages de police ·  [overview](features/font-settings/overview.md)

_terminé, voir [technical.md](features/font-settings/technical.md)_ — 4/4 tasks done

| Done | Issue                                                       | Title                                                           | Blocked by |
|------|-------------------------------------------------------------|-----------------------------------------------------------------|------------|
| [x]  | [#633](https://github.com/marmotz/graphene-term/issues/633) | feat: set the line height and letter spacing                    | —          |
| [x]  | [#637](https://github.com/marmotz/graphene-term/issues/637) | feat: draw box, block and Powerline characters without the font | —          |
| [x]  | [#640](https://github.com/marmotz/graphene-term/issues/640) | feat: choose fallback fonts                                     | #633       |
| [x]  | [#644](https://github.com/marmotz/graphene-term/issues/644) | feat: choose the fonts of bold and italic text                  | #633       |

## Filtrer une sortie sans relancer la commande ·  [overview](features/output-filters/overview.md)

_tâches créées, voir [technical.md](features/output-filters/technical.md)_ — 0/4 tasks done

| Done | Issue                                                       | Title                                                               | Blocked by       |
|------|-------------------------------------------------------------|---------------------------------------------------------------------|------------------|
| [ ]  | [#675](https://github.com/marmotz/graphene-term/issues/675) | feat: filter the output of a finished block with chained text steps | —                |
| [ ]  | [#677](https://github.com/marmotz/graphene-term/issues/677) | feat: copy a filtered output or the equivalent shell command        | #675             |
| [ ]  | [#678](https://github.com/marmotz/graphene-term/issues/678) | feat: filter the output of a running command                        | #675             |
| [ ]  | [#679](https://github.com/marmotz/graphene-term/issues/679) | feat: add a jq step to the output filter                            | #675, #677, #678 |

## Runbooks : des blocs rejouables en Markdown ·  [overview](features/runbooks/overview.md)

_tâches créées, voir [technical.md](features/runbooks/technical.md)_ — 0/6 tasks done

| Done | Issue                                                       | Title                                                              | Blocked by |
|------|-------------------------------------------------------------|--------------------------------------------------------------------|------------|
| [ ]  | [#728](https://github.com/marmotz/graphene-term/issues/728) | feat!: share a single tabbed side panel between help and assistant | —          |
| [ ]  | [#729](https://github.com/marmotz/graphene-term/issues/729) | feat: open a Markdown file as a runbook in the side panel          | #728       |
| [ ]  | [#730](https://github.com/marmotz/graphene-term/issues/730) | feat: insert and run runbook commands in the last active terminal  | #729       |
| [ ]  | [#731](https://github.com/marmotz/graphene-term/issues/731) | feat: fill runbook parameters once for the whole document          | #730       |
| [ ]  | [#732](https://github.com/marmotz/graphene-term/issues/732) | feat: show the status of each runbook command                      | #730       |
| [ ]  | [#733](https://github.com/marmotz/graphene-term/issues/733) | feat: save blocks as a runbook from the export window              | —          |

## Aperçu et valeurs par défaut dans les réglages ·  [overview](features/settings-preview-and-reset/overview.md)

_tâches créées, voir [technical.md](features/settings-preview-and-reset/technical.md)_ — 1/5 tasks done

| Done | Issue                                                       | Title                                                                          | Blocked by |
|------|-------------------------------------------------------------|--------------------------------------------------------------------------------|------------|
| [ ]  | [#663](https://github.com/marmotz/graphene-term/issues/663) | fix(config): keep the comments above a removed key                             | —          |
| [ ]  | [#664](https://github.com/marmotz/graphene-term/issues/664) | feat(settings): mark the modified settings and reset them one by one           | #591, #663 |
| [ ]  | [#665](https://github.com/marmotz/graphene-term/issues/665) | feat(settings): reset a whole section to the default values                    | #664       |
| [ ]  | [#666](https://github.com/marmotz/graphene-term/issues/666) | feat(settings): filter the modified settings                                   | #664       |
| [x]  | [#667](https://github.com/marmotz/graphene-term/issues/667) | feat(settings): preview a terminal next to the theme, font and cursor settings | —          |

## Fenêtre de réglages indépendante ·  [overview](features/settings-window/overview.md)

_tâches créées, voir [technical.md](features/settings-window/technical.md)_ — 4/5 tasks done

| Done | Issue                                                       | Title                                                                 | Blocked by |
|------|-------------------------------------------------------------|-----------------------------------------------------------------------|------------|
| [x]  | [#786](https://github.com/marmotz/graphene-term/issues/786) | refactor(settings): detach the settings view from the terminal window | —          |
| [x]  | [#787](https://github.com/marmotz/graphene-term/issues/787) | feat(settings): run the settings in a dedicated process and window    | #786       |
| [x]  | [#788](https://github.com/marmotz/graphene-term/issues/788) | feat(settings): link the settings process to the terminals            | #787       |
| [x]  | [#789](https://github.com/marmotz/graphene-term/issues/789) | feat(settings): route the terminal actions of the settings window     | #788       |
| [ ]  | [#790](https://github.com/marmotz/graphene-term/issues/790) | feat(settings): open the settings window instead of the settings tab  | #789       |

## Gestionnaire d'hôtes SSH ·  [overview](features/ssh-hosts/overview.md)

_tâches créées, voir [technical.md](features/ssh-hosts/technical.md)_ — 0/5 tasks done

| Done | Issue                                                       | Title                                                    | Blocked by |
|------|-------------------------------------------------------------|----------------------------------------------------------|------------|
| [ ]  | [#734](https://github.com/marmotz/graphene-term/issues/734) | feat: read the host names of ~/.ssh/config               | —          |
| [ ]  | [#736](https://github.com/marmotz/graphene-term/issues/736) | feat: open SSH hosts from the command palette            | #734       |
| [ ]  | [#738](https://github.com/marmotz/graphene-term/issues/738) | feat: match profile rules against the SSH host alias     | —          |
| [ ]  | [#740](https://github.com/marmotz/graphene-term/issues/740) | feat: record the SSH connections that can be reconnected | —          |
| [ ]  | [#742](https://github.com/marmotz/graphene-term/issues/742) | feat: reconnect a dropped SSH connection                 | #740       |

## Blocs avec les marques standard OSC 133 et OSC 7 ·  [overview](features/standard-shell-marks/overview.md)

_tâches créées — voir [technical.md](features/standard-shell-marks/technical.md)_ — 0/3 tasks done

| Done | Issue                                                       | Title                                                             | Blocked by |
|------|-------------------------------------------------------------|-------------------------------------------------------------------|------------|
| [ ]  | [#673](https://github.com/marmotz/graphene-term/issues/673) | feat: command blocks from OSC 133 marks without shell integration | —          |
| [ ]  | [#674](https://github.com/marmotz/graphene-term/issues/674) | feat: split blocks in shells run inside an integrated shell       | #673       |
| [ ]  | [#676](https://github.com/marmotz/graphene-term/issues/676) | feat: take the current directory from OSC 7                       | #674       |

## startup-and-memory

4/9 tasks done

| Done | Issue                                                       | Title                                                               | Blocked by |
|------|-------------------------------------------------------------|---------------------------------------------------------------------|------------|
| [ ]  | [#776](https://github.com/marmotz/graphene-term/issues/776) | perf(renderer): request the GPU device with memory-saving hints     | #634       |
| [ ]  | [#777](https://github.com/marmotz/graphene-term/issues/777) | perf(i18n): parse a language bundle on first use                    | #634       |
| [ ]  | [#778](https://github.com/marmotz/graphene-term/issues/778) | perf(mux): release the client output queue once drained             | #634       |
| [ ]  | [#779](https://github.com/marmotz/graphene-term/issues/779) | build: tune the release profile (LTO, one codegen unit, strip)      | #634       |
| [ ]  | [#780](https://github.com/marmotz/graphene-term/issues/780) | perf(terminal): reduce the synchronized update buffer of each pane  | #634       |
| [x]  | [#626](https://github.com/marmotz/graphene-term/issues/626) | fix(benchmark): count the multiplexing server in the memory figures | —          |
| [x]  | [#628](https://github.com/marmotz/graphene-term/issues/628) | feat(benchmark): record the startup steps of Graphene               | #626       |
| [x]  | [#630](https://github.com/marmotz/graphene-term/issues/630) | feat(benchmark): compare two results and track them at each release | #626, #628 |
| [x]  | [#634](https://github.com/marmotz/graphene-term/issues/634) | perf: profile startup and memory and set the targets                | #626, #628 |

## Historique plus long et compressé ·  [overview](features/compressed-scrollback/overview.md)

_tâches créées, voir [technical.md](features/compressed-scrollback/technical.md)_ — 0/6 tasks done

| Done | Issue                                                       | Title                                                                 | Blocked by |
|------|-------------------------------------------------------------|-----------------------------------------------------------------------|------------|
| [ ]  | [#688](https://github.com/marmotz/graphene-term/issues/688) | perf(timeline): compressed storage for frozen blocks                  | #634       |
| [ ]  | [#689](https://github.com/marmotz/graphene-term/issues/689) | perf(timeline): keep finished blocks compressed                       | #688       |
| [ ]  | [#690](https://github.com/marmotz/graphene-term/issues/690) | feat(scrollback): memory budget per pane instead of a line count      | #689       |
| [ ]  | [#691](https://github.com/marmotz/graphene-term/issues/691) | feat(search): search a compressed history incrementally with progress | #689       |
| [ ]  | [#692](https://github.com/marmotz/graphene-term/issues/692) | perf(mux): compressed pane journal bounded by the memory budget       | #690       |
| [ ]  | [#693](https://github.com/marmotz/graphene-term/issues/693) | feat(mux): replay recent blocks first when a window is taken back     | #692       |

## Reconnaître et grouper ses onglets ·  [overview](features/tab-appearance/overview.md)

_tâches créées, voir [technical.md](features/tab-appearance/technical.md)_ — 0/6 tasks done

| Done | Issue                                                       | Title                                                             | Blocked by |
|------|-------------------------------------------------------------|-------------------------------------------------------------------|------------|
| [ ]  | [#706](https://github.com/marmotz/graphene-term/issues/706) | feat: give a tab a color                                          | —          |
| [ ]  | [#707](https://github.com/marmotz/graphene-term/issues/707) | feat: take the tab color from the profile and the switching rules | #706       |
| [ ]  | [#708](https://github.com/marmotz/graphene-term/issues/708) | feat: show an icon of the running program on each tab             | #706       |
| [ ]  | [#709](https://github.com/marmotz/graphene-term/issues/709) | feat: add named tab groups to the workspace and the session       | #706       |
| [ ]  | [#710](https://github.com/marmotz/graphene-term/issues/710) | feat: show and edit tab groups in the tab bar                     | #709       |
| [ ]  | [#711](https://github.com/marmotz/graphene-term/issues/711) | feat: keep tab colors, icons and groups in layouts                | #708, #709 |

## Importer des thèmes d'autres terminaux ·  [overview](features/theme-import/overview.md)

_tâches créées, voir [technical.md](features/theme-import/technical.md)_ — 0/4 tasks done

| Done | Issue                                                       | Title                                                        | Blocked by |
|------|-------------------------------------------------------------|--------------------------------------------------------------|------------|
| [ ]  | [#680](https://github.com/marmotz/graphene-term/issues/680) | feat: read iTerm2, Kitty, Alacritty and Ghostty theme files  | —          |
| [ ]  | [#681](https://github.com/marmotz/graphene-term/issues/681) | feat: import a theme from the command line                   | #680       |
| [ ]  | [#682](https://github.com/marmotz/graphene-term/issues/682) | feat: import a theme in the theme editor with a live preview | #680       |
| [ ]  | [#683](https://github.com/marmotz/graphene-term/issues/683) | feat: add ten popular built-in themes                        | #680       |

## Alléger et fiabiliser les traductions ·  [overview](features/translations-workflow/overview.md)

_tâches créées, voir [technical.md](features/translations-workflow/technical.md)_ — 0/2 tasks done

| Done | Issue                                                       | Title                                                          | Blocked by |
|------|-------------------------------------------------------------|----------------------------------------------------------------|------------|
| [ ]  | [#622](https://github.com/marmotz/graphene-term/issues/622) | Add a script listing and checking the translations of a branch | —          |
| [ ]  | [#624](https://github.com/marmotz/graphene-term/issues/624) | Drop the review status of translations                         | —          |

## Mode présentation ·  [overview](features/presentation-mode/overview.md)

_tâches créées, voir [technical.md](features/presentation-mode/technical.md)_ — 0/5 tasks done

| Done | Issue                                                       | Title                                                | Blocked by |
|------|-------------------------------------------------------------|------------------------------------------------------|------------|
| [ ]  | [#735](https://github.com/marmotz/graphene-term/issues/735) | Add presentation mode with enlarged pane text        | #712       |
| [ ]  | [#737](https://github.com/marmotz/graphene-term/issues/737) | Mute notifications in presentation mode              | #735       |
| [ ]  | [#739](https://github.com/marmotz/graphene-term/issues/739) | Show shortcuts and special keys in presentation mode | #735, #703 |
| [ ]  | [#741](https://github.com/marmotz/graphene-term/issues/741) | Redact recognized secrets in terminal frames         | #658       |
| [ ]  | [#743](https://github.com/marmotz/graphene-term/issues/743) | Mask secrets on screen in presentation mode          | #735, #741 |

## Partager un bloc sans ses secrets ·  [overview](features/redacted-export/overview.md)

_tâches créées — voir [technical.md](features/redacted-export/technical.md)_ — 0/5 tasks done

| Done | Issue                                                       | Title                                                         | Blocked by |
|------|-------------------------------------------------------------|---------------------------------------------------------------|------------|
| [ ]  | [#658](https://github.com/marmotz/graphene-term/issues/658) | feat: share secret detection and add export redaction         | —          |
| [ ]  | [#659](https://github.com/marmotz/graphene-term/issues/659) | refactor: build the exported picture from captured block rows | —          |
| [ ]  | [#660](https://github.com/marmotz/graphene-term/issues/660) | feat: hide secrets in block exports                           | #658, #659 |
| [ ]  | [#661](https://github.com/marmotz/graphene-term/issues/661) | feat: hide the user, host and home directory in block exports | #660       |
| [ ]  | [#662](https://github.com/marmotz/graphene-term/issues/662) | feat: restore or add redactions in the export preview         | #660       |
