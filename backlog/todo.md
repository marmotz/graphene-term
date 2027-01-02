<!-- backlog-sync 2027-01-01T15:44Z — GENERATED, do not hand-edit. Regenerate: skill backlog-sync -->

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

_terminé, voir [technical.md](features/block-diff/technical.md)_ — 7/7 tasks done

| Done | Issue                                                       | Title                                                                   | Blocked by       |
|------|-------------------------------------------------------------|-------------------------------------------------------------------------|------------------|
| [x]  | [#721](https://github.com/marmotz/graphene-term/issues/721) | Add the block comparison engine                                         | —                |
| [x]  | [#722](https://github.com/marmotz/graphene-term/issues/722) | Compare two selected blocks in a comparison tab                         | #721, #595       |
| [x]  | [#723](https://github.com/marmotz/graphene-term/issues/723) | Side-by-side view, swap and difference navigation in the comparison tab | #722             |
| [x]  | [#724](https://github.com/marmotz/graphene-term/issues/724) | Ignore dates, durations and identifiers in a block comparison           | #722             |
| [x]  | [#725](https://github.com/marmotz/graphene-term/issues/725) | Copy a block comparison as a unified diff                               | #722             |
| [x]  | [#726](https://github.com/marmotz/graphene-term/issues/726) | Compare a block with its previous run or with a marked block            | #722             |
| [x]  | [#727](https://github.com/marmotz/graphene-term/issues/727) | Compare blocks with runs from the block history                         | #726, #627, #641 |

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

## Gestionnaire d'hôtes SSH ·  [overview](features/ssh-hosts/overview.md)

_terminé — voir [technical.md](features/ssh-hosts/technical.md)_ — 5/5 tasks done

| Done | Issue                                                       | Title                                                    | Blocked by |
|------|-------------------------------------------------------------|----------------------------------------------------------|------------|
| [x]  | [#734](https://github.com/marmotz/graphene-term/issues/734) | feat: read the host names of ~/.ssh/config               | —          |
| [x]  | [#736](https://github.com/marmotz/graphene-term/issues/736) | feat: open SSH hosts from the command palette            | #734       |
| [x]  | [#738](https://github.com/marmotz/graphene-term/issues/738) | feat: match profile rules against the SSH host alias     | —          |
| [x]  | [#740](https://github.com/marmotz/graphene-term/issues/740) | feat: record the SSH connections that can be reconnected | —          |
| [x]  | [#742](https://github.com/marmotz/graphene-term/issues/742) | feat: reconnect a dropped SSH connection                 | #740       |

## Blocs avec les marques standard OSC 133 et OSC 7 ·  [overview](features/standard-shell-marks/overview.md)

_tâches créées — voir [technical.md](features/standard-shell-marks/technical.md)_ — 2/7 tasks done

| Done | Issue                                                       | Title                                                             | Blocked by |
|------|-------------------------------------------------------------|-------------------------------------------------------------------|------------|
| [ ]  | [#673](https://github.com/marmotz/graphene-term/issues/673) | feat: command blocks from OSC 133 marks without shell integration | —          |
| [ ]  | [#674](https://github.com/marmotz/graphene-term/issues/674) | feat: split blocks in shells run inside an integrated shell       | #673       |
| [x]  | [#676](https://github.com/marmotz/graphene-term/issues/676) | feat: take the current directory from OSC 7                       | #674       |
| [x]  | [#824](https://github.com/marmotz/graphene-term/issues/824) | feat: full integration in a shell typed by hand | — |
| [ ]  | [#825](https://github.com/marmotz/graphene-term/issues/825) | feat: full integration in shells opened by sudo | #824 |
| [ ]  | [#826](https://github.com/marmotz/graphene-term/issues/826) | feat: full integration in shells opened by su | #824 |
| [ ]  | [#827](https://github.com/marmotz/graphene-term/issues/827) | feat: full integration in container shells (docker, podman) | #824 |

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

## Mode présentation ·  [overview](features/presentation-mode/overview.md)

_tâches créées, voir [technical.md](features/presentation-mode/technical.md)_ — 0/5 tasks done

| Done | Issue                                                       | Title                                                | Blocked by |
|------|-------------------------------------------------------------|------------------------------------------------------|------------|
| [ ]  | [#735](https://github.com/marmotz/graphene-term/issues/735) | Add presentation mode with enlarged pane text        | #712       |
| [ ]  | [#737](https://github.com/marmotz/graphene-term/issues/737) | Mute notifications in presentation mode              | #735       |
| [ ]  | [#739](https://github.com/marmotz/graphene-term/issues/739) | Show shortcuts and special keys in presentation mode | #735, #703 |
| [ ]  | [#741](https://github.com/marmotz/graphene-term/issues/741) | Redact recognized secrets in terminal frames         | #658       |
| [ ]  | [#743](https://github.com/marmotz/graphene-term/issues/743) | Mask secrets on screen in presentation mode          | #735, #741 |

## Enregistrement de session ·  [overview](features/session-recording/overview.md)

_tâches créées, voir [technical.md](features/session-recording/technical.md)_ — 0/9 tasks done

| Done | Issue                                                       | Title                                                        | Blocked by       |
|------|-------------------------------------------------------------|--------------------------------------------------------------|------------------|
| [ ]  | [#798](https://github.com/marmotz/graphene-term/issues/798) | Record a pane into memory                                    | —                |
| [ ]  | [#799](https://github.com/marmotz/graphene-term/issues/799) | Write a recording as an asciicast v2 file                    | #798             |
| [ ]  | [#800](https://github.com/marmotz/graphene-term/issues/800) | Add the recording export window                              | #798, #799       |
| [ ]  | [#801](https://github.com/marmotz/graphene-term/issues/801) | Mask secrets in the recording export                         | #800, #658, #741 |
| [ ]  | [#802](https://github.com/marmotz/graphene-term/issues/802) | Export a recording as a GIF                                  | #800             |
| [ ]  | [#803](https://github.com/marmotz/graphene-term/issues/803) | Record a whole tab                                           | #800             |
| [ ]  | [#804](https://github.com/marmotz/graphene-term/issues/804) | Record the whole window                                      | #803             |
| [ ]  | [#805](https://github.com/marmotz/graphene-term/issues/805) | Mask secrets drawn by the interface while recording a window | #804, #658       |
| [ ]  | [#806](https://github.com/marmotz/graphene-term/issues/806) | Show the interface in the GIF of a window recording          | #802, #804, #805 |

## Réorganiser le menu du clic droit ·  [overview](features/context-menu-reorg/overview.md)

_terminé, voir [technical.md](features/context-menu-reorg/technical.md)_ — 2/2 tasks done

| Done | Issue                                                       | Title                                                     | Blocked by             |
|------|-------------------------------------------------------------|-----------------------------------------------------------|------------------------|
| [x]  | [#817](https://github.com/marmotz/graphene-term/issues/817) | Group the pane and block menus into sections and submenus | #684, #685, #686, #687 |
| [x]  | [#818](https://github.com/marmotz/graphene-term/issues/818) | Group the tab menu into sections                          | #817                   |
