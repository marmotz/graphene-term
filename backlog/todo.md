<!-- backlog-sync 2026-12-27T22:30Z — GENERATED, do not hand-edit. Regenerate: skill backlog-sync -->

# Backlog

## Gestion des fenêtres et des onglets ·  [overview](features/window-tab-management/overview.md)

_tâches créées, voir [technical.md](features/window-tab-management/technical.md)_ — 0/6 tasks done

| Done | Issue                                                       | Title                                                  | Blocked by |
|------|-------------------------------------------------------------|--------------------------------------------------------|------------|
| [ ]  | [#592](https://github.com/marmotz/graphene-term/issues/592) | feat: open a new window from a shortcut or the palette | #581       |
| [ ]  | [#594](https://github.com/marmotz/graphene-term/issues/594) | feat: toggle full screen                               | #581       |
| [ ]  | [#596](https://github.com/marmotz/graphene-term/issues/596) | feat: reopen closed tabs and panes                     | #581       |
| [ ]  | [#598](https://github.com/marmotz/graphene-term/issues/598) | feat(mux): move panes between server windows           | —          |
| [ ]  | [#600](https://github.com/marmotz/graphene-term/issues/600) | feat: move a tab to another window                     | #598       |
| [ ]  | [#601](https://github.com/marmotz/graphene-term/issues/601) | feat: detach a tab by dragging it out of the window    | #600       |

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

## Durée, code de sortie et actions sur les blocs ·  [overview](features/block-header-details/overview.md)

_tâches créées — voir [technical.md](features/block-header-details/technical.md)_ — 0/4 tasks done

| Done | Issue                                                       | Title                                                        | Blocked by |
|------|-------------------------------------------------------------|--------------------------------------------------------------|------------|
| [ ]  | [#593](https://github.com/marmotz/graphene-term/issues/593) | Block header bar with duration and exit code                 | —          |
| [ ]  | [#595](https://github.com/marmotz/graphene-term/issues/595) | Show the start time of a command in the block header bar     | #593       |
| [ ]  | [#597](https://github.com/marmotz/graphene-term/issues/597) | Live duration of the running command in the block header bar | #593, #595 |
| [ ]  | [#599](https://github.com/marmotz/graphene-term/issues/599) | Copy and menu buttons on the block header bar                | #593       |

## Historique de blocs persistant ·  [overview](features/block-history/overview.md)

_tâches créées, voir [technical.md](features/block-history/technical.md)_ — 0/8 tasks done

| Done | Issue                                                       | Title                                                    | Blocked by       |
|------|-------------------------------------------------------------|----------------------------------------------------------|------------------|
| [ ]  | [#623](https://github.com/marmotz/graphene-term/issues/623) | Add the encrypted block history store                    | —                |
| [ ]  | [#625](https://github.com/marmotz/graphene-term/issues/625) | Record finished blocks in the history, opt-in            | #623, #595       |
| [ ]  | [#627](https://github.com/marmotz/graphene-term/issues/627) | Mask secrets before writing blocks to the history        | #625             |
| [ ]  | [#629](https://github.com/marmotz/graphene-term/issues/629) | History exclusions and SSH host allow list               | #625             |
| [ ]  | [#632](https://github.com/marmotz/graphene-term/issues/632) | Private panes and tabs not recorded in the history       | #625             |
| [ ]  | [#636](https://github.com/marmotz/graphene-term/issues/636) | Record commands finished while no window was attached    | #625, #632, #595 |
| [ ]  | [#641](https://github.com/marmotz/graphene-term/issues/641) | Block history search window                              | #625             |
| [ ]  | [#645](https://github.com/marmotz/graphene-term/issues/645) | Copy, reinsert, erase and export from the history window | #641             |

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

## Déclarer chaque option de configuration une seule fois ·  [overview](features/config-option-table/overview.md)

_tâches créées, voir [technical.md](features/config-option-table/technical.md)_ — 0/6 tasks done

| Done | Issue                                                       | Title                                                                               | Blocked by |
|------|-------------------------------------------------------------|-------------------------------------------------------------------------------------|------------|
| [ ]  | [#586](https://github.com/marmotz/graphene-term/issues/586) | refactor(config): read the TOML root in one place                                   | —          |
| [ ]  | [#587](https://github.com/marmotz/graphene-term/issues/587) | refactor(config): share the reading of the lists of tables                          | —          |
| [ ]  | [#588](https://github.com/marmotz/graphene-term/issues/588) | refactor(config): share the creation and renaming of profile and layout files       | —          |
| [ ]  | [#589](https://github.com/marmotz/graphene-term/issues/589) | test(config): pin the behaviour of the simple options and their documented defaults | #586, #587 |
| [ ]  | [#590](https://github.com/marmotz/graphene-term/issues/590) | refactor(config): add the option table for the first sections                       | #589       |
| [ ]  | [#591](https://github.com/marmotz/graphene-term/issues/591) | refactor(config): describe every simple option in the table                         | #590       |

## Premiers pas et aide aux débutants ·  [overview](features/first-steps/overview.md)

_tâches créées, voir [technical.md](features/first-steps/technical.md)_ — 0/5 tasks done

| Done | Issue                                                       | Title                                                       | Blocked by |
|------|-------------------------------------------------------------|-------------------------------------------------------------|------------|
| [ ]  | [#668](https://github.com/marmotz/graphene-term/issues/668) | feat: first-launch onboarding window with shortcuts step    | —          |
| [ ]  | [#669](https://github.com/marmotz/graphene-term/issues/669) | feat: theme and font steps in the onboarding window         | #668       |
| [ ]  | [#670](https://github.com/marmotz/graphene-term/issues/670) | feat: assistant provider step in the onboarding window      | #669       |
| [ ]  | [#671](https://github.com/marmotz/graphene-term/issues/671) | feat: diagnose common command failures                      | —          |
| [ ]  | [#672](https://github.com/marmotz/graphene-term/issues/672) | feat: show failure explanations under the last failed block | #671       |

## Réglages de police ·  [overview](features/font-settings/overview.md)

_tâches créées, voir [technical.md](features/font-settings/technical.md)_ — 0/4 tasks done

| Done | Issue                                                       | Title                                                           | Blocked by |
|------|-------------------------------------------------------------|-----------------------------------------------------------------|------------|
| [ ]  | [#633](https://github.com/marmotz/graphene-term/issues/633) | feat: set the line height and letter spacing                    | —          |
| [ ]  | [#637](https://github.com/marmotz/graphene-term/issues/637) | feat: draw box, block and Powerline characters without the font | —          |
| [ ]  | [#640](https://github.com/marmotz/graphene-term/issues/640) | feat: choose fallback fonts                                     | #633       |
| [ ]  | [#644](https://github.com/marmotz/graphene-term/issues/644) | feat: choose the fonts of bold and italic text                  | #633       |

## Contraste et information sans la couleur ·  [overview](features/high-contrast/overview.md)

_tâches créées — voir [technical.md](features/high-contrast/technical.md)_ — 0/5 tasks done

| Done | Issue                                                       | Title                                                               | Blocked by |
|------|-------------------------------------------------------------|---------------------------------------------------------------------|------------|
| [ ]  | [#638](https://github.com/marmotz/graphene-term/issues/638) | Mark failed blocks with a dashed stripe and a cross                 | —          |
| [ ]  | [#642](https://github.com/marmotz/graphene-term/issues/642) | Tell failed and paused progress bars apart without color            | —          |
| [ ]  | [#646](https://github.com/marmotz/graphene-term/issues/646) | Add a minimum contrast setting for terminal text                    | —          |
| [ ]  | [#648](https://github.com/marmotz/graphene-term/issues/648) | Add high contrast dark and light themes                             | —          |
| [ ]  | [#649](https://github.com/marmotz/graphene-term/issues/649) | Use the high contrast themes when the system asks for more contrast | #648       |

## Sélection au clavier ·  [overview](features/keyboard-selection/overview.md)

_tâches créées, voir [technical.md](features/keyboard-selection/technical.md)_ — 0/5 tasks done

| Done | Issue                                                       | Title                                                            | Blocked by |
|------|-------------------------------------------------------------|------------------------------------------------------------------|------------|
| [ ]  | [#631](https://github.com/marmotz/graphene-term/issues/631) | feat(timeline): freeze the history view while new output arrives | —          |
| [ ]  | [#635](https://github.com/marmotz/graphene-term/issues/635) | feat: enter a keyboard copy mode and move its cursor             | #631       |
| [ ]  | [#639](https://github.com/marmotz/graphene-term/issues/639) | feat: select and copy text in copy mode                          | #635       |
| [ ]  | [#643](https://github.com/marmotz/graphene-term/issues/643) | feat: jump between blocks and fold them in copy mode             | #639       |
| [ ]  | [#647](https://github.com/marmotz/graphene-term/issues/647) | feat: put the copy mode cursor on search results                 | #639       |

## Davantage de paquets et de plateformes ·  [overview](features/more-packages/overview.md)

_tâches créées, voir [technical.md](features/more-packages/technical.md)_ — 0/7 tasks done

| Done | Issue                                                       | Title                                               | Blocked by |
|------|-------------------------------------------------------------|-----------------------------------------------------|------------|
| [ ]  | [#650](https://github.com/marmotz/graphene-term/issues/650) | Release Linux ARM64 packages                        | —          |
| [ ]  | [#651](https://github.com/marmotz/graphene-term/issues/651) | Publish the AUR package for aarch64                 | #650       |
| [ ]  | [#652](https://github.com/marmotz/graphene-term/issues/652) | Sign the release RPM packages with a repository key | —          |
| [ ]  | [#653](https://github.com/marmotz/graphene-term/issues/653) | Publish a signed apt repository on GitHub Pages     | #652       |
| [ ]  | [#654](https://github.com/marmotz/graphene-term/issues/654) | Publish a signed dnf repository on GitHub Pages     | #652, #653 |
| [ ]  | [#655](https://github.com/marmotz/graphene-term/issues/655) | Publish a Homebrew cask in marmotz/homebrew-tap     | —          |
| [ ]  | [#656](https://github.com/marmotz/graphene-term/issues/656) | Add a Nix flake for Linux                           | —          |

## Filtrer une sortie sans relancer la commande ·  [overview](features/output-filters/overview.md)

_tâches créées, voir [technical.md](features/output-filters/technical.md)_ — 0/4 tasks done

| Done | Issue                                                       | Title                                                               | Blocked by       |
|------|-------------------------------------------------------------|---------------------------------------------------------------------|------------------|
| [ ]  | [#675](https://github.com/marmotz/graphene-term/issues/675) | feat: filter the output of a finished block with chained text steps | —                |
| [ ]  | [#677](https://github.com/marmotz/graphene-term/issues/677) | feat: copy a filtered output or the equivalent shell command        | #675             |
| [ ]  | [#678](https://github.com/marmotz/graphene-term/issues/678) | feat: filter the output of a running command                        | #675             |
| [ ]  | [#679](https://github.com/marmotz/graphene-term/issues/679) | feat: add a jq step to the output filter                            | #675, #677, #678 |

## Barre de titre des panneaux plus discrète ·  [overview](features/pane-title-bar/overview.md)

_tâches créées, voir [technical.md](features/pane-title-bar/technical.md)_ — 0/1 tasks done

| Done | Issue                                                       | Title                                        | Blocked by |
|------|-------------------------------------------------------------|----------------------------------------------|------------|
| [ ]  | [#604](https://github.com/marmotz/graphene-term/issues/604) | Make the pane title bars thinner and neutral | —          |

## Terminal rapide sous Wayland ·  [overview](features/quick-terminal-wayland/overview.md)

_tâches créées, voir [technical.md](features/quick-terminal-wayland/technical.md)_ — 0/2 tasks done

| Done | Issue                                                       | Title                                                                       | Blocked by |
|------|-------------------------------------------------------------|-----------------------------------------------------------------------------|------------|
| [ ]  | [#602](https://github.com/marmotz/graphene-term/issues/602) | feat(quick-terminal): run the quick terminal through XWayland under Wayland | —          |
| [ ]  | [#603](https://github.com/marmotz/graphene-term/issues/603) | feat(quick-terminal): global hotkey through the XDG portal under Wayland    | #602       |

## Partager un bloc sans ses secrets ·  [overview](features/redacted-export/overview.md)

_tâches créées — voir [technical.md](features/redacted-export/technical.md)_ — 0/5 tasks done

| Done | Issue                                                       | Title                                                         | Blocked by |
|------|-------------------------------------------------------------|---------------------------------------------------------------|------------|
| [ ]  | [#658](https://github.com/marmotz/graphene-term/issues/658) | feat: share secret detection and add export redaction         | —          |
| [ ]  | [#659](https://github.com/marmotz/graphene-term/issues/659) | refactor: build the exported picture from captured block rows | —          |
| [ ]  | [#660](https://github.com/marmotz/graphene-term/issues/660) | feat: hide secrets in block exports                           | #658, #659 |
| [ ]  | [#661](https://github.com/marmotz/graphene-term/issues/661) | feat: hide the user, host and home directory in block exports | #660       |
| [ ]  | [#662](https://github.com/marmotz/graphene-term/issues/662) | feat: restore or add redactions in the export preview         | #660       |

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

_tâches créées, voir [technical.md](features/settings-preview-and-reset/technical.md)_ — 0/5 tasks done

| Done | Issue                                                       | Title                                                                          | Blocked by |
|------|-------------------------------------------------------------|--------------------------------------------------------------------------------|------------|
| [ ]  | [#663](https://github.com/marmotz/graphene-term/issues/663) | fix(config): keep the comments above a removed key                             | —          |
| [ ]  | [#664](https://github.com/marmotz/graphene-term/issues/664) | feat(settings): mark the modified settings and reset them one by one           | #591, #663 |
| [ ]  | [#665](https://github.com/marmotz/graphene-term/issues/665) | feat(settings): reset a whole section to the default values                    | #664       |
| [ ]  | [#666](https://github.com/marmotz/graphene-term/issues/666) | feat(settings): filter the modified settings                                   | #664       |
| [ ]  | [#667](https://github.com/marmotz/graphene-term/issues/667) | feat(settings): preview a terminal next to the theme, font and cursor settings | —          |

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

## Démarrage plus rapide et mémoire réduite ·  [overview](features/startup-and-memory/overview.md)

_tâches créées, voir [technical.md](features/startup-and-memory/technical.md)_ — 0/4 tasks done

| Done | Issue                                                       | Title                                                               | Blocked by |
|------|-------------------------------------------------------------|---------------------------------------------------------------------|------------|
| [ ]  | [#626](https://github.com/marmotz/graphene-term/issues/626) | fix(benchmark): count the multiplexing server in the memory figures | —          |
| [ ]  | [#628](https://github.com/marmotz/graphene-term/issues/628) | feat(benchmark): record the startup steps of Graphene               | #626       |
| [ ]  | [#630](https://github.com/marmotz/graphene-term/issues/630) | feat(benchmark): compare two results and track them at each release | #626, #628 |
| [ ]  | [#634](https://github.com/marmotz/graphene-term/issues/634) | perf: profile startup and memory and set the targets                | #626, #628 |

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

## Interface cohérente et palette plus lisible ·  [overview](features/ui-consistency/overview.md)

_tâches créées, voir [technical.md](features/ui-consistency/technical.md)_ — 0/14 tasks done

| Done | Issue                                                       | Title                                                   | Blocked by             |
|------|-------------------------------------------------------------|---------------------------------------------------------|------------------------|
| [ ]  | [#695](https://github.com/marmotz/graphene-term/issues/695) | Common egui modal, first used by the name box           | —                      |
| [ ]  | [#696](https://github.com/marmotz/graphene-term/issues/696) | Draw the command palette in egui                        | #695                   |
| [ ]  | [#697](https://github.com/marmotz/graphene-term/issues/697) | Command palette: groups and an icon per group           | #696                   |
| [ ]  | [#698](https://github.com/marmotz/graphene-term/issues/698) | Draw the snippet parameters box in egui                 | #695                   |
| [ ]  | [#699](https://github.com/marmotz/graphene-term/issues/699) | Draw the dialogs in egui                                | #695                   |
| [ ]  | [#700](https://github.com/marmotz/graphene-term/issues/700) | Draw the context menus in egui                          | #695                   |
| [ ]  | [#701](https://github.com/marmotz/graphene-term/issues/701) | Permanent egui layer and tab bar in egui                | #697, #698, #699, #700 |
| [ ]  | [#702](https://github.com/marmotz/graphene-term/issues/702) | Draw pane title bars, search bar and tmux cards in egui | #701                   |
| [ ]  | [#703](https://github.com/marmotz/graphene-term/issues/703) | Draw banners, bubbles and key hints in egui             | #701                   |
| [ ]  | [#704](https://github.com/marmotz/graphene-term/issues/704) | Share the naming row and text field of the settings     | —                      |
| [ ]  | [#705](https://github.com/marmotz/graphene-term/issues/705) | Split the assistant provider form of the settings       | —                      |
| [ ]  | [#712](https://github.com/marmotz/graphene-term/issues/712) | Stack toasts with information and error levels          | #703                   |
| [ ]  | [#715](https://github.com/marmotz/graphene-term/issues/715) | Show one-off banners as toasts                          | #712                   |
| [ ]  | [#717](https://github.com/marmotz/graphene-term/issues/717) | Report silent failures in a toast                       | #712                   |

## Mode présentation ·  [overview](features/presentation-mode/overview.md)

_tâches créées, voir [technical.md](features/presentation-mode/technical.md)_ — 0/5 tasks done

| Done | Issue                                                       | Title                                                | Blocked by |
|------|-------------------------------------------------------------|------------------------------------------------------|------------|
| [ ]  | [#735](https://github.com/marmotz/graphene-term/issues/735) | Add presentation mode with enlarged pane text        | #712       |
| [ ]  | [#737](https://github.com/marmotz/graphene-term/issues/737) | Mute notifications in presentation mode              | #735       |
| [ ]  | [#739](https://github.com/marmotz/graphene-term/issues/739) | Show shortcuts and special keys in presentation mode | #735, #703 |
| [ ]  | [#741](https://github.com/marmotz/graphene-term/issues/741) | Redact recognized secrets in terminal frames         | #658       |
| [ ]  | [#743](https://github.com/marmotz/graphene-term/issues/743) | Mask secrets on screen in presentation mode          | #735, #741 |

## Site web de Graphene Term ·  [overview](features/website/overview.md)

_tâches créées, voir [technical.md](features/website/technical.md)_ — 1/6 tasks done

| Done | Issue                                                       | Title                                                                  | Blocked by       |
|------|-------------------------------------------------------------|------------------------------------------------------------------------|------------------|
| [x]  | [#744](https://github.com/marmotz/graphene-term/issues/744) | Publish the guide as an Astro Starlight site                           | —                |
| [ ]  | [#745](https://github.com/marmotz/graphene-term/issues/745) | Capture the site screenshots in five languages and two themes          | —                |
| [ ]  | [#746](https://github.com/marmotz/graphene-term/issues/746) | Add a release script which prepares version, changelog and screenshots | #745             |
| [ ]  | [#747](https://github.com/marmotz/graphene-term/issues/747) | Present the features on the site landing page                          | #744, #745       |
| [ ]  | [#748](https://github.com/marmotz/graphene-term/issues/748) | Add a download page which proposes the right file for the system       | #744             |
| [ ]  | [#749](https://github.com/marmotz/graphene-term/issues/749) | Deploy the site to GitHub Pages on graphene.marmotz.dev                | #744, #747, #748 |
