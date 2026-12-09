# Affichage du terminal après retour : conception technique

Décisions produit : [overview.md](overview.md).

## Vue d'ensemble

```
serveur --mux                                   fenêtre (client)
  garde les PTY et leurs journaux                 term du pane créé à la taille
  ── Attached { panes, sizes } ──────────────▶   taille enregistrée notée par pane
  ── Replay { pane, journal brut } ─────────▶    grille du term ← taille enregistrée
                                                  rejoue le journal : fidèle
                                                  grille du term ← taille réelle
                                                  (reflow unique du contenu juste)
```

Principe : le rejoué ne se fait plus dans la grille courante du pane, mais dans une
grille **à la taille que le pane avait quand sa sortie a été écrite** — la taille du
PTY, que le serveur connaît toujours. Le rejoué est alors fidèle par construction,
quelle que soit la forme de la fenêtre à ce moment-là (maximisation X11 pas encore
reçue, fenêtre reprise d'une autre largeur, écran différent), et un unique
redimensionnement reflow le contenu juste vers la taille réelle.

La cause du bug (voir [overview.md](overview.md)) : la fenêtre est créée cachée à sa
taille de création, les panes sont créés à cette taille
([src/app/application.rs:490](../../../src/app/application.rs) lit `window.inner_size()`
avant l'affichage), le journal est rejoué dedans
([src/app/application.rs:453](../../../src/app/application.rs), « Replayed at their
final size, the window having its final shape »), et la maximisation X11 n'arrive
qu'ensuite ([src/app/redraw.rs:79](../../../src/app/redraw.rs), `MaximizeHold` ne
protège que le premier dessin). Le rejoué tourne donc dans une grille bien plus
étroite que la fenêtre maximisée : les remontées de curseur (`CSI n A`) des
programmes qui redessinent sur place (nala, ratatui, barres de progression) ratent
leur ligne, et chaque étape intermédiaire s'empile.

## Alternatives écartées

| Alternative | Pourquoi non |
|-------------|--------------|
| Différer le rejoué jusqu'à la forme finale de la fenêtre (s'accrocher au `MaximizeHold`) | Ne couvre que la course de démarrage : un rattachement dans une fenêtre d'une autre taille resterait mutilé. Ajoute un état différé dans `Session` et une fenêtre vide pendant l'attente. |
| Rejouer deux fois (à la taille de création, puis réinitialiser et rejouer à la taille finale) | Double l'analyse des journaux (jusqu'à 64 Mio par pane, `JOURNAL_CAP`), exige une réinitialisation de `Term` et de `Timeline` qui n'existe pas, et laisse voir le contenu erroné entre les deux. |
| Prédire la taille maximisée (zone de travail X11) | Fragile selon le gestionnaire de fenêtres et les écrans ; une prédiction fausse retombe dans le bug ; ne couvre pas non plus les tailles légitimement changées. |

## Le protocole porte la taille enregistrée

- La réponse d'attachement gagne la taille de chaque pane :
  `json::Attached` ([src/mux/protocol.rs:491](../../../src/mux/protocol.rs)) reçoit
  `sizes: Vec<PaneSize>`, alignée sur `panes`, avec
  `#[serde(default)]` déjà en place sur la structure. `PaneSize` : la
  [`PtySize`](../../../src/mux/protocol.rs:67) du pane (`cols`, `rows`,
  `cell_width`, `cell_height`).
- Compatibilité inter-versions, dans les deux sens, sans nouveau mécanisme :
  le protocole ignore les champs JSON inconnus et les champs absents prennent leur
  défaut ([src/mux/protocol.rs:7-17](../../../src/mux/protocol.rs)). Un vieux serveur
  n'envoie pas `sizes` → comportement actuel ; une vieille fenêtre ignore `sizes` →
  comportement actuel. Seuls `Hello` et `Upgrade` sont gelés, et ils ne changent pas.
- Le serveur lit la taille dans le PTY lui-même :
  `Pty::size()` ([src/mux/server/pty.rs:128](../../../src/mux/server/pty.rs)), passé
  en `pub(crate)`, retourne le `TIOCGWINSZ` courant. Le gestionnaire d'attachement
  ([src/mux/server/mod.rs:732-747](../../../src/mux/server/mod.rs)) a déjà la liste
  des panes sous la main : une boucle ajoute la taille de chacun à la réponse. Une
  lecture en échec donne `PtySize` par défaut (`cols = 0`), que le client traite
  comme « inconnue ».
- Conversion retour : `winsize()` ([src/mux/server/pty.rs:189](../../../src/mux/server/pty.rs))
  écrit `ws_xpixel = cols * cell_width` ; la conversion inverse récupère
  `cell_width = ws_xpixel / cols` (et de même en hauteur), `0` si `cols = 0`.
  Les dimensions de cellule ne servent qu'aux placements d'images kitty pendant le
  rejoué ; `0` fait retomber sur celles de la fenêtre courante.
- La passation entre binaires (`handoff.rs`) transmet les descripteurs de PTY : le
  `winsize` survit tel quel à une mise à jour, aucune taille à ajouter au handoff.

## Le client rejoue à la taille enregistrée, puis redimensionne

- `Connection::attach` ([src/mux/client.rs:607](../../../src/mux/client.rs)) garde la
  taille reçue par pane dans le `PaneOutput` correspondant : nouveau champ
  `recorded: Option<WindowSize>` (conversion `PtySize` → `WindowSize`, inverse de
  `pty_size`, [src/mux/client.rs:1048](../../../src/mux/client.rs)). `adopt`
  ([src/mux/client.rs:598](../../../src/mux/client.rs)) ne change pas : rien n'arrive
  au pane avant l'attachement.
- `PaneOutput::replay` ([src/mux/client.rs:403](../../../src/mux/client.rs)) gère la
  taille enregistrée de bout en bout, en tenant le verrou du `Term` :
  1. si `recorded` est présent, redimensionne le `Term` et la cellule du lecteur
     (`reader.set_cell_size`, comme `Connection::resize`
     [src/mux/client.rs:703](../../../src/mux/client.rs) le fait) à la taille
     enregistrée ;
  2. rejoue le journal comme aujourd'hui (`reader.seek`, `timeline.start_at`,
     analyse par morceaux) ;
  3. redimensionne le `Term` à `output.size`, la taille réelle courante du pane :
     un unique reflow du contenu juste.
- L'ordre des événements ne peut plus mal tourner : le `Resized` de la maximisation
  X11 arrive avant ou après le rejoué, dans les deux cas le contenu est rejoué fidèle
  puis reflowé vers la taille du moment (et reflowé encore si la fenêtre change
  ensuite — même chemin que le redimensionnement d'une fenêtre vivante).
- Le `Resize` envoyé au serveur après le rejoué
  ([src/mux/client.rs:931-936](../../../src/mux/client.rs)) reste : le programme
  reçoit son `SIGWINCH` et redessine, comme aujourd'hui.
- La taille de création du `Term` dans `Terminal::attach`
  ([src/terminal/mod.rs:489](../../../src/terminal/mod.rs)) reste ce qu'elle est :
  un espace vide avant le rejoué, sans effet sur lui.
- Le journal, le `trim`, les `patch` d'images et les replis
  ([src/mux/journal.rs](../../../src/mux/journal.rs)) sont décalés en octets
  absolus : un redimensionnement de grille ne les touche pas.

## Conséquences vérifiées

- `finish_attach` ([src/app/attach.rs:146](../../../src/app/attach.rs)) garde sa
  place et son ordre ; aucun changement dans `src/app/`.
- La timeline se construit pendant le rejoué à la taille enregistrée, puis le reflow
  ne touche que la grille du `Term` — exactement ce que vit une fenêtre vivante que
  l'utilisateur redimensionne ; les blocs gardent leurs lignes enregistrées.
- Les tests d'intégration existants (`tests/mux_client.rs`) parlent au serveur réel :
  les nouveaux champs JSON sont ignorés par le lecteur d'une vieille version et lus
  par la même version ; rien à migrer.
- Le quick terminal suit le même chemin de rejoué et en bénéficie sans changement
  propre.

## Tests

- `src/mux/protocol.rs` : la trame `Attached` de la liste de round-trip
  (autour de [src/mux/protocol.rs:922](../../../src/mux/protocol.rs)) gagne ses
  `sizes` ; un test décode une réponse sans `sizes` (vieux serveur) vers le défaut.
- `src/mux/server` : le gestionnaire d'attachement répond avec la taille du PTY de
  chaque pane ; lecture en échec → taille inconnue.
- `src/mux/client.rs` (harnais `pane`/`shown`
  [src/mux/client.rs:1265-1311](../../../src/mux/client.rs)) :
  - un flux redessiné sur place pour 30 colonnes, rejoué dans un pane de 20 colonnes
    avec `recorded = 30`, est identique au même flux parsé vivant à 30 puis
    redimensionné à 20 : aucune frame empilée, reflow unique du contenu juste ;
  - sans taille enregistrée (`recorded = None`), le comportement actuel est conservé
    (le rejoué à 20 colonnes d'un flux de 30 empile les frames : garde-fou documenté) ;
  - le rejoué à taille identique reste fidèle (garde-fou déjà vérifié pendant la
    reproduction).
- `tests/mux_client.rs` : la fenêtre reprise
  (`a_window_taken_back_shows_what_its_program_printed_and_goes_on`) voit la réponse
  d'attachement transporter les tailles de bout en bout.

## Documentation et changeset

- Changeset `fix` : après un redémarrage (mise à jour, plantage) ou la reprise d'une
  fenêtre détachée, le contenu du terminal revient tel qu'il était, y compris ce que
  les programmes redessinent sur place (barres de progression, boîtes de
  téléchargement).
- Pas de page de doc à modifier : aucun réglage, raccourci ni commande ne change ; la
  documentation décrit déjà ce comportement comme attendu, le correctif le rend vrai.

## Découpage en tâches d'implémentation

1. [#459 — Protocole mux : la réponse d'attachement porte la taille enregistrée de chaque pane](https://github.com/marmotz/graphene-term/issues/459)
2. [#460 — Serveur mux : répondre à l'attachement avec la taille du PTY de chaque pane](https://github.com/marmotz/graphene-term/issues/460) (dépend de #459)
3. [#461 — Client mux : rejouer le journal à la taille enregistrée du pane, puis redimensionner](https://github.com/marmotz/graphene-term/issues/461) (dépend de #459)
4. [#462 — Reprise d'une fenêtre : tests de bout en bout et changeset](https://github.com/marmotz/graphene-term/issues/462) (dépend de #460 et #461)
