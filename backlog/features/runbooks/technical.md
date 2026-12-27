# Conception technique : runbooks

Décisions produit : [overview.md](overview.md).

## 1. Panneau latéral unique à onglets

État : [layout.rs](../../../src/assistant/panel/layout.rs) place l'assistant et l'aide côte
à côte, et ne les réunit sous des onglets que si le terminal garderait moins de
`BESIDE_COLUMNS` colonnes.

- Un seul panneau à droite, à toute largeur. Contenus : aide, assistant, runbook. Barre
  d'onglets (`TAB_HEIGHT`) seulement à partir de deux contenus ouverts.
- Le calcul devient pur et neutre dans `renderer/chrome/side_panel.rs` : `Side` gagne
  `Runbook`, `Sides` porte `terminal`, `content: Option<(Side, Rect)>` et `tabs`.
  `BESIDE_COLUMNS` et `shared` disparaissent ; `help::beside_panel` reste.
- Une seule largeur, bornée par `help::panel_width`, enregistrée dans la clé actuelle
  `panel_width` de `help.json` ([help.rs:29](../../../src/state/help.rs#L29)). Le plafond
  de 50 % propre à l'assistant et sa largeur séparée disparaissent.
- `assistant.front` ([assistant_panel.rs:36](../../../src/app/assistant_panel.rs#L36))
  remonte en `Session::side_front` ; `side_layout`, `over_side`, `show_side`, les onglets
  de [widgets.rs](../../../src/app/redraw/widgets.rs) et `help_panel.rs` suivent.
- Raccourci d'un panneau : devant, il le ferme ; derrière, il passe devant (comportement
  actuel des onglets).

Écarté : un troisième panneau côte à côte (largeur insuffisante, trois règles de largeur).

## 2. Module `runbook`

Nouvelle famille `src/runbook/`, à ajouter à `docs/dev/architecture/modules.md`.

| Fichier | Rôle |
|---|---|
| `mod.rs` | runbook ouvert : chemin, document, valeurs des paramètres, états (pur) |
| `panel.rs` | dessin egui, requêtes renvoyées à la session |
| `watcher.rs` | surveillance du fichier |

La session le branche dans `app/runbook_panel.rs`, sur le modèle de `help_panel.rs`. Un
runbook par fenêtre ; un autre le remplace. Il n'est pas restauré au redémarrage.

## 3. Ouverture et lecture

- `Action::OpenRunbook` (`open_runbook`, sans raccourci par défaut), dans la palette.
  Sélecteur `rfd` filtré sur `.md`, sur un thread, résultat par un `UserEvent`, comme
  [export/mod.rs:304](../../../src/app/export/mod.rs#L304).
- Analyse par `help::markdown::Document::parse`. `Block::Code(Inline)` perd aujourd'hui le
  langage ([markdown.rs](../../../src/help/markdown.rs)) : il devient
  `Code { language: Option<String>, text: Inline }`. Shell : `bash`, `sh`, `zsh`, `fish`,
  `shell`.
- Affichage par `help/view.rs`, rendu paramétrable pour les boutons d'un bloc de code
  (l'aide garde son seul bouton copier). Liens `http(s)` ouverts par `opener`, les autres
  ignorés.
- Fichier illisible : message dans le panneau et `warn`.
- `watcher.rs` : `notify` sur le dossier parent, avec le `PollWatcher` sous macOS comme
  [config/watcher.rs](../../../src/config/watcher.rs). Relecture groupée ; fichier
  disparu : dernier document conservé, message affiché.

## 4. Insérer, exécuter, copier

Cible : le pane actif de la fenêtre (`workspace.input_targets()`), c'est-à-dire le dernier
terminal actif. Il porte un repère tant que le runbook est devant.

- **Insérer** : `insert_untyped`
  ([copy_paste.rs:106](../../../src/app/copy_paste.rs#L106)), le chemin des snippets :
  collage, broadcast, bannière des caractères cachés, sans besoin de l'intégration shell.
- **Exécuter** (blocs shell) : `Pane::execute_command`
  ([pane.rs:989](../../../src/terminal/pane.rs#L989)) sur chaque cible. La ligne tapée est
  mise de côté puis rendue. Un `Refusal` (pas au prompt, shell sans intégration, plusieurs
  lignes) désactive le bouton avec sa raison, comme dans
  [rich.rs](../../../src/assistant/panel/rich.rs). `accept_untyped` est vérifié avant.
- **Copier** : toujours possible, caractères cachés compris, comme aujourd'hui dans l'aide.

Écarté : envoyer la commande suivie d'un retour sans mise de côté : elle se collerait à la
ligne en cours.

## 5. Paramètres

- Noms trouvés par `snippets::template::names` dans chaque bloc de code. `{{.Names}}` n'est
  pas un nom et reste du texte.
- S'il manque une valeur, la popup des snippets s'ouvre sur la commande, préremplie des
  valeurs connues. `Overlay::SnippetPopup`
  ([app/mod.rs:186](../../../src/app/mod.rs#L186)) porte en plus la suite à donner
  (snippet, insertion ou exécution d'un runbook) ; `SnippetFill` expose ses valeurs.
- Les valeurs connues sont listées en tête du panneau ; un clic les modifie.
- **Copier** remplit les valeurs connues et laisse les autres en `{{nom}}`.

## 6. État des commandes

- Une commande est identifiée par son texte et son rang parmi les textes identiques, ce
  qui conserve les états à la relecture du fichier.
- À l'insertion ou l'exécution, on note par cible `(PaneId, BlockId courant, texte envoyé)` :
  le bloc courant garde son identifiant une fois terminé
  ([timeline/mod.rs](../../../src/timeline/mod.rs)).
- Le bloc est rattaché si sa commande est exactement le texte envoyé (retours de fin
  ignorés). Sinon (commande modifiée, `Ctrl+C`), aucun état.
- Affichage : en cours, réussie, échouée, durée, pour le pane actif au moment du clic. Le
  dernier état terminé est mémorisé dans le runbook, donc conservé après éviction du bloc
  ou fermeture du pane.
- Sans intégration shell : aucun état.

## 7. Enregistrer des blocs comme runbook

- `Format::Runbook` dans la fenêtre d'export
  ([export/mod.rs:35](../../../src/timeline/export/mod.rs#L35)), rendu par
  `timeline/export/runbook.rs` : un bloc ```` ```bash ```` par commande, délimiteur allongé
  si la commande contient des accents graves, blocs sans commande ignorés. Nom proposé :
  `graphene-runbook.md`.
- Le format Markdown actuel (bloc `console` avec sortie) ne change pas.

Écarté : une option du format Markdown (deux contenus sans rapport derrière un même nom).

## 8. Tests et documentation

- Tests purs : disposition du panneau, langage des blocs de code, rendu `runbook`,
  rattachement des états, valeurs des paramètres. Tests de formes egui pour les boutons et
  les onglets.
- Nouvelle page `runbooks.md` (cinq langues, `pages!`), mise à jour de `assistant.md`
  (panneau côte à côte), `command-blocks.md` (export), `README`, `docs/dev/`.
- Aucune clé de configuration nouvelle.

## Découpage en tâches d'implémentation

| Tâche | Issue | Dépend de |
|---|---|---|
| Panneau latéral unique à onglets | [#728](https://github.com/marmotz/graphene-term/issues/728) | |
| Ouvrir un fichier Markdown comme runbook | [#729](https://github.com/marmotz/graphene-term/issues/729) | #728 |
| Insérer et exécuter les commandes | [#730](https://github.com/marmotz/graphene-term/issues/730) | #729 |
| Paramètres | [#731](https://github.com/marmotz/graphene-term/issues/731) | #730 |
| État des commandes | [#732](https://github.com/marmotz/graphene-term/issues/732) | #730 |
| Enregistrer des blocs comme runbook | [#733](https://github.com/marmotz/graphene-term/issues/733) | |
