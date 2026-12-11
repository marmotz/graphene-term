# Conception technique : position conservée dans les paramètres

Voir [overview.md](overview.md).

## Cause

Quitter les paramètres détruit tout l'état de la vue :

- `Session::leave_settings` ([settings_tab.rs:56](../../../src/app/settings_tab.rs#L56))
  prend `self.settings` et le jette. Tous les chemins de sortie y passent : `Escape`
  ([egui.rs:165](../../../src/app/egui.rs#L165)), changement et création d'onglet
  ([panes.rs:105](../../../src/app/panes.rs#L105)).
- `App::open_settings` ([application.rs:731](../../../src/app/application.rs#L731))
  reconstruit un `SettingsTab` avec `View::default()`
  ([mod.rs:91](../../../src/settings/mod.rs#L91)).
- Le défilement et le repli des dossiers de snippets sont dans la mémoire egui, perdue
  avec la couche egui (sauf si l'aide est ouverte).

## Solution retenue

La session garde une mémoire de la position, extraite de la vue à la sortie et rendue à
l'ouverture suivante.

Alternatives écartées :

- Garder le `SettingsTab` caché : `settings.is_some()` signifie « affiché »
  ([settings_tab.rs:34](../../../src/app/settings_tab.rs#L34)), et le modèle serait
  périmé après un rechargement de configuration.
- Garder la `View` entière : elle contient les saisies en cours, qui doivent être
  abandonnées. Une mémoire explicite évite d'en conserver par oubli.
- Garder la couche egui : elle ne contient ni la section ni le filtre, et garde ses
  ressources GPU.

### Mémoire

Dans `src/settings/view/mod.rs`, une structure `ViewMemory` (`Default`) exportée par
`settings` :

| Champ | Source |
|---|---|
| `section` | `View::section` |
| `scroll` | décalage vertical du panneau central (nouveau) |
| `filter` | `View::filter` |
| `unfolded`, `unfolded_before_filter` | idem |
| `added` | ordre des raccourcis ajoutés, pour que les lignes ne changent pas |
| `closed_folders` | dossiers de snippets repliés (nouveau) |

- `View::memory(&self) -> ViewMemory` et `View::restore(memory) -> View`.
- `restore` laisse tout le reste par défaut (capture, conflit, nom, sélecteur, saisies,
  formulaire de snippet).
- `restore` ne passe pas par `select_section`
  ([view/mod.rs:299](../../../src/settings/view/mod.rs#L299)), qui efface filtre et
  groupes.
- `focus_filter = section == KeyboardShortcuts && scroll == 0.0` : le focus ne doit pas
  déplacer la position retrouvée.

### Défilement

Dans `View::show` ([view/mod.rs:273](../../../src/settings/view/mod.rs#L273)) :

- `View` gagne `scroll: f32` et `restore_scroll: Option<f32>`.
- `restore_scroll.take()` est appliqué une fois par
  `ScrollArea::vertical_scroll_offset`.
- `scroll` est relu à chaque frame depuis `output.state.offset.y`.

Le changement de section dans la barre latérale garde son comportement actuel.

À vérifier à l'implémentation (egui 0.37) : une frame à plusieurs passes ne doit pas
perdre le décalage restauré. Le test sur deux frames ci-dessous le couvre.

### Dossiers de snippets

Dans `src/settings/view/snippets.rs` :

- `SnippetsUi` gagne `closed: BTreeSet<PathBuf>`.
- `folder_body` ([snippets.rs:367](../../../src/settings/view/snippets.rs#L367)) passe
  à `default_open(!closed.contains(path))` et bascule l'entrée quand
  `header_response.clicked()`.
- `SnippetsUi::clear` ([snippets.rs:69](../../../src/settings/view/snippets.rs#L69))
  réinitialise tout : il doit désormais préserver `closed`.

L'arbre est lu avant le premier dessin
([redraw.rs:414](../../../src/app/redraw.rs#L414)), le défilement restauré s'applique
donc au contenu complet.

### Session

- `Session` ([mod.rs:293](../../../src/app/mod.rs#L293)) gagne
  `settings_memory: ViewMemory`.
- `leave_settings` y écrit `settings.memory()` après `settings.leave()`.
- `SettingsTab::open` reçoit la mémoire et construit `View::restore(memory)`.
- Une section demandée explicitement (`open_requested_settings`,
  [application.rs:771](../../../src/app/application.rs#L771)) reste prioritaire :
  `show_section` s'applique après la restauration. Si la section demandée diffère,
  `select_section` doit aussi remettre le défilement en haut ; si c'est la même, la
  position est gardée.

Une session correspond à une fenêtre : la mémoire est donc par fenêtre, en mémoire vive
seulement.

## Tests

- `memory` puis `restore` rend section, filtre, groupes, ordre des raccourcis et
  dossiers repliés.
- `restore` n'a ni capture, ni conflit, ni nom, ni sélecteur, ni formulaire en cours.
- `restore` ne demande le focus du filtre que sur la section Raccourcis non défilée.
- Dessin sur deux frames : le décalage restauré est appliqué et conservé.
- Un dossier replié le reste après `restore` et après `SnippetsUi::clear`.
- Un `show_section` vers une autre section après `restore` repart en haut.

## Documentation

- Pages des paramètres de `docs/{en,fr,es,de,it}/` : préciser que la position est
  conservée jusqu'à la fermeture de la fenêtre.
- Un changeset `fix` dans les cinq langues.
- `README` et `docs/dev/` : rien à changer (ni module ni flux nouveau).

## Découpage en tâches d'implémentation

Une seule tâche :

- [#479](https://github.com/marmotz/graphene-term/issues/479) : conserver la position
  dans les paramètres (mémoire, défilement, dossiers de snippets, tests, documentation,
  changeset).
