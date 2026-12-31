# Importer des thèmes : conception technique

Voir [overview.md](overview.md).

## Existant

- Un thème est un TOML lu clé par clé dans une `Palette` ; les 40 clés sont listées par
  `ColorKey` ([src/theme/mod.rs](../../../src/theme/mod.rs)). Une couleur absente garde
  celle de `graphene-night`.
- Il n'y a pas de couleur propre aux blocs : `BlockColors` les calcule depuis la palette
  ([src/renderer/frame.rs](../../../src/renderer/frame.rs)). Seules les clés `[ui]` sont à
  déduire.
- `derive_hint_colors` complète déjà les quatre couleurs `hint_*`.
- `theme::edit` écrit les fichiers utilisateur de façon atomique ; le watcher surveille
  `themes/`.
- L'éditeur ([src/settings/view/theme_editor.rs](../../../src/settings/view/theme_editor.rs))
  écrit chaque changement sur disque : il n'a pas de notion de thème non enregistré.
- La CLI est analysée à la main dans [src/main.rs](../../../src/main.rs) (`command`,
  `FLAGS`, `VALUED`).

## Noyau : `src/theme/import/`

Fichiers : `mod.rs` (détection, résultat, erreurs), `iterm.rs`, `kitty.rs`,
`alacritty.rs`, `ghostty.rs`, `derive.rs`, chacun avec ses tests. Mettre à jour
`docs/dev/architecture/modules.md`.

`import(path) -> Result<Imported { name, palette, warnings }, ImportError>`. Le nom est le
nom du fichier sans extension, sans point initial. Fichier limité à 1 Mio.

| Format | Détection | Lu |
| --- | --- | --- |
| iTerm2 | `.itermcolors` | plist : `Ansi 0..15 Color`, `Foreground`, `Background`, `Cursor`, `Cursor Text`, `Selection`, `Selected Text` ; composantes réelles de 0 à 1 |
| Alacritty | `.toml` | `colors.primary`, `colors.normal`, `colors.bright`, `colors.cursor`, `colors.selection` |
| Kitty | contenu `clé valeur` | `foreground`, `background`, `cursor`, `cursor_text_color`, `selection_*`, `color0..15` |
| Ghostty | contenu `clé = valeur` | `palette = N=couleur`, `foreground`, `background`, `cursor-color`, `cursor-text`, `selection-*` |

- Couleurs acceptées : hexadécimal (`#rrggbb`, `rrggbb`, `0xrrggbb`, `#rgb`). Les noms X11 et autres
  syntaxes (OKLCH) donnent un avertissement et la couleur est traitée comme absente.
  Écarté : embarquer la table X11, rare dans les fichiers de thème.
- Valeurs spéciales (`none`, `CellForeground`, `cell-foreground`…) : absentes. Pour
  `selection_foreground`, cela donne « garder la couleur du texte ».
- Ignorés : couleurs d'indice 16 à 255 (non exprimables dans un thème Graphene), couleurs
  d'interface de Kitty, `import` d'Alacritty et `include` de Kitty (avertissement).
- iTerm2 : l'espace `P3` ou calibré est lu comme du sRGB.
- Sans `background` ni `foreground`, ou fichier illisible : l'import échoue.
- Lecture du plist : crate `plist` (version à vérifier à l'implémentation). Écarté :
  analyse XML maison.

## Couleurs déduites (`derive.rs`)

Couleurs absentes :

- `cursor` = texte, `cursor_text` = fond, `selection_background` = mélange fond/texte 25 % ;
- couleur vive absente = la normale ;
- couleur normale absente = celle de `graphene-night` ou `graphene-day` selon la
  luminosité du fond.

Interface (`blend` existant, « mélange N % » = fond vers texte) :

| Clé | Valeur |
| --- | --- |
| `tab_bar_background` | thème sombre : fond vers noir 20 % ; clair : mélange 8 % |
| `tab_active_background` | mélange 12 % |
| `tab_active_text`, `palette_text` | texte |
| `tab_inactive_text` | mélange 65 % |
| `pane_border` | mélange 25 % |
| `pane_broadcast` | cyan vif |
| `palette_background` | mélange 8 % |
| `palette_selection_background` | mélange 18 % |
| `palette_match` | sombre : jaune vif ; clair : jaune |
| `banner_background` | rouge |
| `banner_text` | noir ou blanc, le plus contrasté sur le rouge |
| `search_match_background` | fond vers jaune 30 % |
| `search_current_background` | fond vers jaune 55 % |

Les clés `hint_*` restent à `derive_hint_colors`.

## Écriture et conflits

Nouvelle fonction `theme::edit::create(config_dir, name, palette, replace)` : TOML complet
avec un commentaire d'origine, écriture atomique.

| Nom déjà pris par | Choix offerts |
| --- | --- |
| un thème utilisateur | remplacer ou renommer |
| un thème intégré ou caché | renommer seulement |

## Ligne de commande

`graphene --import-theme <fichier> [--name <nom>] [--replace]`

- `Command::ImportTheme` ; `--import-theme` et `--name` dans `VALUED`, `--replace` dans
  `FLAGS`. Le message d'erreur de `value()`, figé sur `--restore-session`, devient
  générique.
- Enregistre sans activer le thème. Affiche le chemin écrit et les avertissements.
- Conflit sans `--replace`, nom intégré, ou dossier de configuration absent : message sur
  stderr, code 1.
- Aide `HELP` mise à jour, en anglais comme le reste.

## Éditeur de thèmes

- Bouton « Importer » à côté d'« Ouvrir le dossier des thèmes ». Sélecteur `rfd` non
  bloquant, sur le modèle de `ask_path`
  ([src/app/export/mod.rs](../../../src/app/export/mod.rs)) ; les réglages ont leur propre
  processus, la réponse passe par `Reply::ThemeFile`.
- Les couleurs du brouillon sont envoyées aux terminaux avec `held` : ils les reprennent
  après chaque rechargement.
- `SettingsModel` garde un brouillon `{ name, palette, warnings }`, en mémoire seulement.
  `edited_theme` et `edited_palette` le renvoient ; les changements de couleur le modifient
  sans écrire.
- `live_preview` renvoie la palette du brouillon (avec la couleur du sélecteur ouvert),
  même s'il n'est pas le thème actif.
- Pendant un brouillon : champ de nom, « Enregistrer », « Annuler », avertissements. Le
  sélecteur de thème est désactivé ; Dupliquer, Renommer, Supprimer sont masqués. Fermer
  l'onglet abandonne le brouillon.
- « Enregistrer » écrit le fichier et l'ajoute à la liste, **sans l'activer** : le terminal
  reprend le thème actif, l'éditeur reste sur le thème importé. En conflit, le choix
  remplacer/renommer s'affiche sous le nom.

Écarté : écrire le fichier dès l'import et le supprimer à l'annulation (le watcher
rechargerait, et un arrêt brutal laisserait le fichier).

## Thèmes intégrés

Dracula, Nord, Tokyo Night, One Dark, Rosé Pine, Rosé Pine Dawn, Everforest Dark,
Kanagawa, Ayu Dark, Nightfox.

- Un fichier par thème dans `themes/`, produit avec l'import puis ajusté à la main, avec
  la notice de licence en tête (le mot `Copyright` la conserve à la duplication), et une
  entrée dans `BUILT_IN`.
- Licences vérifiées dans les dépôts amont : les dix thèmes sont sous licence MIT, aucun
  n'est retiré. Chaque fichier nomme sa source en tête.
- Un fichier utilisateur du même nom continue de masquer le thème intégré.

## Documentation et traductions

`themes.md` (cinq langues), README (fonctionnalité et comparatif), `docs/dev`, messages
`i18n`, changeset, selon `AGENTS.md`. Aucune clé de configuration nouvelle.

## Découpage en tâches d'implémentation

- [#680](https://github.com/marmotz/graphene-term/issues/680) : Lecture des quatre formats, couleurs déduites, écriture
- [#681](https://github.com/marmotz/graphene-term/issues/681) : Import en ligne de commande (dépend de #680)
- [#682](https://github.com/marmotz/graphene-term/issues/682) : Import dans l'éditeur avec aperçu en direct (dépend de #680)
- [#683](https://github.com/marmotz/graphene-term/issues/683) : Dix thèmes intégrés (dépend de #680)
