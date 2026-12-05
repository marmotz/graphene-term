# Triggers sur regex : conception technique

Décisions produit : [overview.md](overview.md).

## État actuel

- **Sortie** : le thread de lecture passe chaque lecture à `OutputReader::parse` (`src/terminal/pty.rs:340`), qui l'applique au `Term` vivant puis à la timeline (`Timeline::apply`, `src/timeline/mod.rs:415`). Pendant une commande, le grid vivant ne contient que sa sortie : l'en-tête est détaché au signal `start`, la sortie entière l'est au signal `end` (`src/timeline/mod.rs:455`).
- **Notifications** : la timeline met en file des `PaneNotice` (`src/timeline/mod.rs:172`), relevées par le thread UI au `Wakeup` (`src/app/terminal_events.rs:38`) puis filtrées par `notifications::wanted` et `watched` (`src/platform/notifications/mod.rs:38`). Au rejeu d'un journal, la file est vidée (`PaneOutput::replay`, `src/mux/client.rs:403`).
- **Recherche** : `search::regex` construit un `RegexSearch` d'alacritty à partir d'un texte, avec les options regex et casse (`src/search/mod.rs:83`) ; `find` parcourt les lignes d'un grid avec `RegexIter` (`src/search/mod.rs:430`). Les correspondances sont peintes par `Frame::highlight_matches` (`src/renderer/frame.rs:717`), appelé depuis `src/app/redraw.rs:253`.
- **Configuration** : `config.toml` et `keybindings.toml` sont lus clé par clé (`src/config/files.rs:33`) et surveillés par le même watcher (`src/config/watcher.rs:106`). `config.toml` n'a aucun tableau de tables et `ConfigEdit` n'écrit qu'une clé à la fois.
- **Réglages** : treize sections (`i18n::SettingsSection`, `src/i18n.rs:176`), dessinées par egui dans la zone de contenu, panneaux masqués.

## Module

Nouveau module `src/timeline/triggers.rs` (pur), dans la famille `timeline` : jeu de triggers compilé, scanner du bloc en cours, surlignages d'une vue. Les triggers prêts à l'emploi sont dans `src/timeline/triggers/presets.rs`. La lecture du fichier va dans `src/config/triggers.rs`, la section des réglages dans `src/settings/view/triggers.rs`.

## Fichier `triggers.toml`

Un fichier à part, à côté de `keybindings.toml`, lu et rechargé de la même façon (`files::load_from`, `reload_from`, `watched_file`). Créé à la première écriture depuis les réglages, jamais à vide au démarrage.

```toml
# Trigger prêt à l'emploi : le motif vient de Graphene.
[[trigger]]
preset = "errors"
enabled = true

[[trigger]]
name = "Déploiement terminé"
pattern = 'deployed to (\w+)'
regex = true              # défaut false : texte littéral
case_sensitive = false    # défaut false
highlight = "line"        # "match", "line" ; absent : pas de surlignage
color = "green"           # red, yellow, green, blue, magenta, cyan ; défaut yellow
notify = true             # défaut false
bookmark = false          # défaut false
enabled = true            # défaut true
```

- Une entrée `preset` prend le motif, les options et les actions du trigger prêt à l'emploi. Les clés d'action (`highlight`, `color`, `notify`, `bookmark`) peuvent les remplacer ; `name`, `pattern`, `regex` et `case_sensitive` y sont refusés.
- Lecture entrée par entrée, comme le reste de la configuration : une entrée invalide (motif vide, regex invalide, preset inconnu, nom manquant, valeur hors liste) est rapportée avec sa ligne et ignorée, les autres restent actives. Au rechargement, une erreur de syntaxe garde le jeu précédent.
- `Config` reçoit `triggers: Vec<TriggerConfig>`.

Écartés : `[[triggers]]` dans `config.toml`, qui obligeait `ConfigEdit`, la complétion et `prune` à gérer les tableaux de tables ; la copie du motif à l'activation d'un preset, qui le figeait à la version d'activation.

## Triggers prêts à l'emploi

Définis dans `presets.rs`, livrés désactivés (absents du fichier). Motifs indicatifs, à valider sur des sorties réelles enregistrées en fixtures (cargo, npm, pytest, gcc, make, sudo, ssh) :

| Id | Motif (regex) | Actions par défaut |
|---|---|---|
| `errors` | `\b(error\|ERROR\|Error)(\[\w+\])?:\|\bpanicked at\b\|^Traceback \(most recent call last\)\|^\s*FAIL(ED)?\b` | surligner la ligne, rouge |
| `warnings` | `\b(warning\|WARNING\|Warning\|WARN)(\[\w+\])?:` | surligner la ligne, jaune |
| `build-finished` | `^test result:\|^Tests?:\s+\d+\|\bBUILD (SUCCESSFUL\|FAILED)\b\|^\s*Finished .* target\(s\) in` | notifier |
| `password` | `(?i)(password\|passphrase\|mot de passe)[^:]*:\s*$` | notifier |

Leur nom affiché est traduit (`i18n`), pas écrit dans le fichier.

## Jeu compilé

`Triggers` contient, par trigger actif : un identifiant stable (`preset:<id>` ou `user:<index>`), son nom, son `RegexSearch` construit par `search::regex` (même syntaxe et mêmes options que la recherche d'historique) et ses actions. Il porte un numéro de génération, incrémenté à chaque rechargement qui le change.

- `RegexIter` demande un `&mut RegexSearch` : chaque timeline garde sa copie (`RegexSearch` est `Clone`), le thread UI la sienne pour les surlignages.
- `Session::apply_config` (`src/app/refresh.rs:110`) appelle `Timeline::set_triggers`, comme `set_scrollback`.
- Une correspondance tient dans une ligne logique (lignes repliées comprises) : le scanner et les surlignages partent toujours du début de cette ligne.

## Actions : le scanner

`Timeline` reçoit `triggers: Triggers`, et `Current` reçoit `fired: HashSet<TriggerId>`, vidé au signal `start`. Un trigger est **épuisé** pour le bloc quand toutes ses actions ponctuelles (notifier, poser un signet) ont eu lieu ; un trigger qui ne fait que surligner n'est jamais scanné ici.

### Quand

1. **Pendant la commande** : à la fin de chaque `OutputReader::parse`, `Timeline::scan_triggers(term)`, si `current.phase == Running`, hors écran alternatif et hors rejeu. Il parcourt l'écran visible du grid vivant, du haut au curseur, ligne du curseur comprise (une invite `Password:` n'a pas de saut de ligne), pour les triggers non épuisés.
2. **À la fin de la commande** : au signal `end`, avant `detach`, un dernier passage sur toute la sortie (historique compris) pour les triggers encore non épuisés.

Le premier passage donne la réactivité (une demande de mot de passe notifie aussitôt) ; le second rattrape les lignes passées dans l'historique entre deux lectures, sans compter les lignes. Une même correspondance vue deux fois ne fait rien de plus : les actions sont ponctuelles.

Écartés : suivre la dernière ligne examinée, faux dès que l'historique du grid vivant est plein (alacritty ne compte pas les lignes perdues) ; examiner le texte brut des octets, qui voit les séquences d'échappement et les retours en arrière.

### Ce que fait une correspondance

- **Notifier** : `PaneNotice::Trigger { name, line }` en file, `line` étant la ligne logique rognée, tronquée à 200 caractères. `notifications::wanted` l'accepte toujours (l'utilisateur l'a demandée), `watched`, le compteur et la limite de débit s'appliquent comme aux autres. Titre : le nom du trigger ; corps : la ligne.
- **Poser un signet** sur le bloc en cours, par le module `timeline::bookmarks` de [block-bookmarks](../block-bookmarks/technical.md) : un bloc non marqué est marqué au nom du trigger, un signet sans nom reçoit ce nom, un signet nommé est laissé tel quel. Le changement de la liste des plages protégées suit le chemin normal des signets. Un signet retiré par l'utilisateur pendant la commande ne revient pas : le trigger est déjà épuisé.

### Rejeu

`PaneOutput::replay` appelle `Timeline::pause_triggers(true)` avant de parser le journal et `false` après. Les notifications seraient de toute façon vidées, mais un signet posé pendant le rejeu reviendrait après avoir été retiré : les signets de la reprise viennent du layout.

### Changement du jeu

`set_triggers` garde `fired` pour les identifiants qui restent. Un trigger modifié pendant une commande peut donc la notifier une seconde fois : accepté.

## Surlignage

Calculé au dessin, sur les seules lignes affichées : il s'applique donc à l'historique dès qu'un trigger change, sans rien recalculer d'autre.

- `triggers::highlights(triggers, rows, timeline, live) -> Vec<Highlight>` : pour chaque source de la vue qui est une sortie (`RowSource::Output`, ou `RowSource::Live` pendant une commande), la plage de lignes affichée, étendue vers le haut jusqu'au début de la ligne logique, est parcourue par chaque trigger qui surligne.
- `search::find` devient `search::find_in(term, regex, lines)`, une plage de lignes en paramètre ; la recherche l'appelle sur tout le grid.
- `Highlight { source, range, color, line }` : en mode `line`, toutes les cellules des lignes de la ligne logique ; en mode `match`, celles de la correspondance.
- `Frame::highlight_triggers` peint le fond : `blend(bg, couleur ANSI du thème, 0.35)` (`frame::blend`, `src/renderer/frame.rs:183`). Le texte garde ses couleurs. Appelé avant `highlight_matches`, pour que la recherche reste visible par-dessus. Deux triggers sur la même cellule : le dernier du fichier gagne.
- `FrameKey` (`src/app/redraw.rs:29`) reçoit la génération du jeu, sinon le cache garderait l'ancien surlignage.
- Ni l'en-tête (prompt et commande), ni l'écran alternatif, ni un panneau sans intégration shell (aucun bloc n'y est en `Running`).

Écarté : un `Searcher` par trigger sur tout l'historique, qui re-parcourrait tout le grid vivant à chaque lecture.

## Réglages

Nouvelle section `SettingsSection::Triggers`, après Notifications.

### Liste

- En haut, les triggers prêts à l'emploi : interrupteur avec le nom à côté, description courte en texte faible dessous. Activer écrit `[[trigger]] preset = "..."` ; désactiver écrit `enabled = false` s'il y a des remplacements, sinon retire l'entrée.
- Dessous, les triggers de l'utilisateur, dans l'ordre du fichier : interrupteur et nom, actions en texte faible, boutons « Modifier » et « Supprimer » alignés à droite comme les lignes des raccourcis. Puis le bouton « Ajouter un trigger ».
- Un preset a aussi « Personnaliser » : copie son motif et ses actions dans un nouveau trigger utilisateur, désactive le preset et ouvre l'éditeur.

### Éditeur

Remplace la liste dans la section, avec « Enregistrer » et « Annuler » (`Escape`).

- Nom ; motif, avec les interrupteurs Regex et Casse à sa droite, comme la barre de recherche. Une regex invalide s'affiche sous le champ et désactive « Enregistrer ».
- Actions : trois cases. Sous « Surligner », un choix Correspondance / Ligne et un choix de couleur (pastille et nom), visibles seulement quand la case est cochée.
- **Aperçu**, sous les actions : « N correspondances dans les blocs récents » puis jusqu'à 50 lignes, la plus récente en haut, la correspondance sur le fond du surlignage choisi. Source : le panneau actif du classeur au moment de l'ouverture. Calculé par un `Searcher` (`Zone::Output`), relancé à chaque modification du motif ou des options. Sans panneau ou sans bloc : « Aucune sortie à prévisualiser ».
- `SettingsTab::open` reçoit la source de l'aperçu : les `Arc` du `Term` et de la timeline de ce panneau. Verrouillés le temps d'une recherche, dans l'ordre `term` puis `timeline`.

### Écriture

`config::edit::triggers` (nouveau) édite `triggers.toml` avec `toml_edit` : ajouter, remplacer, retirer la n-ième entrée `[[trigger]]`, en gardant les commentaires des autres. Écriture atomique (`write_atomic`) puis rechargement, comme une modification de `config.toml`. Un fichier illisible désactive la section, comme pour `config.toml`.

## Créer un trigger depuis une sélection

- Nouvelle action `create_trigger` (`Action::ALL`, palette), sans raccourci par défaut, et entrée « Créer un trigger » du menu du clic droit sous « Copier » (`context_menu::pane_menu`, `src/renderer/chrome/context_menu.rs:159`). Proposée seulement avec une sélection non vide.
- `Session.settings_requested: bool` devient `Option<SettingsRequest>` (`Open`, `NewTrigger { pattern }`). L'onglet s'ouvre sur la section Triggers, éditeur ouvert, nom vide, motif = la première ligne de la sélection rognée, Regex désactivé : le texte reste littéral.

## Tests

- **Lecture** : entrée complète, valeurs par défaut, preset avec remplacements, clés refusées sur un preset, regex invalide et preset inconnu rapportés sans bloquer les autres, rechargement après une erreur de syntaxe.
- **Écriture** : ajouter, remplacer, retirer une entrée en gardant les commentaires ; activer et désactiver un preset.
- **Scanner** : notification à la première correspondance seulement ; ligne sans saut de ligne (`Password: `) ; ligne passée dans l'historique rattrapée au signal `end` ; rien à l'invite, sur l'écran alternatif ni pendant le rejeu ; signet posé, nom donné à un signet sans nom, signet nommé gardé, signet retiré non reposé.
- **Presets** : chaque motif contre les fixtures de sorties réelles, correspondances attendues et faux positifs connus.
- **Surlignage** : mode ligne et mode correspondance sur une ligne repliée commençant au-dessus de la vue, en-tête jamais surligné, recherche peinte par-dessus, génération dans `FrameKey`.
- **Réglages** : modèle de la section (liste, éditeur, aperçu, compteur, regex invalide), formes dessinées de la liste et de l'éditeur.
- **Menu et palette** : « Créer un trigger » seulement avec une sélection, éditeur prérempli.
- **Bench** : `benches/render.rs`, parse de la fixture `cat` avec les quatre presets actifs, comparé à sans.

## Documentation

- `docs/en/` et `docs/fr/` : nouvelle page `triggers.md` (fichier, presets, éditeur, limites : une ligne logique, sortie des commandes seulement, rien sans intégration shell), index `README.md`, renvois depuis `command-blocks.md` et `configuration.md`.
- `README.md` et `README.fr.md` : fonctionnalités, tableau de comparaison après vérification des autres terminaux.
- `docs/dev/architecture.md` (modules, section Command blocks, réglages, fichiers de configuration) et `docs/dev/decisions.md` (deux passages du scanner, surlignage au dessin, fichier à part).
- `i18n/*.ftl` pour les libellés et les noms des presets, un changeset `feature`.

## Dépendances

- L'action « poser un signet » suppose `timeline::bookmarks` livré ([block-bookmarks](../block-bookmarks/technical.md), #366 et #367). Le reste n'en dépend pas : les tâches peuvent commencer sans, la case « Poser un signet » arrivant avec la tâche qui l'ajoute.

## Découpage en tâches d'implémentation

1. [#430](https://github.com/marmotz/graphene-term/issues/430) : lecture de `triggers.toml`, presets et jeu compilé.
2. [#433](https://github.com/marmotz/graphene-term/issues/433) : surlignage dans la sortie des commandes (dépend de #430).
3. [#434](https://github.com/marmotz/graphene-term/issues/434) : scanner et notification (dépend de #430).
4. [#435](https://github.com/marmotz/graphene-term/issues/435) : poser un signet (dépend de #434, #366, #367).
5. [#438](https://github.com/marmotz/graphene-term/issues/438) : section des réglages et écriture de `triggers.toml` (dépend de #430).
6. [#440](https://github.com/marmotz/graphene-term/issues/440) : éditeur et aperçu en direct (dépend de #438).
7. [#442](https://github.com/marmotz/graphene-term/issues/442) : créer un trigger depuis une sélection (dépend de #440).
