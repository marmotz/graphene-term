# Conception technique : clés de configuration inconnues

Voir [overview.md](overview.md) pour les décisions produit.

## État actuel

- Toutes les erreurs de fichiers forment une seule liste ([application.rs:1306](../../../src/app/application.rs), [hotkey.rs:54](../../../src/app/hotkey.rs)) : configuration, thème, profils, puis raccourci global. `Banner::config_errors` ([banner.rs:29](../../../src/renderer/banner.rs)) montre la première et le nombre des autres, sans action.
- Un clic n'importe où ferme ce bandeau ([geometry.rs:70](../../../src/app/geometry.rs)).
- `FrameBanner` porte une seule paire de couleurs pour tous les bandeaux empilés ([frame.rs:104](../../../src/renderer/frame.rs), [redraw.rs:226](../../../src/app/redraw.rs), [scene.rs:900](../../../src/renderer/scene.rs)).
- Les réglages listent les clés inconnues de `errors.config` sans le nom du fichier ([view/mod.rs:1457](../../../src/settings/view/mod.rs), [model.rs:1862](../../../src/settings/model.rs)). Celles des thèmes et des profils sont mêlées aux autres erreurs, dans leur section (`theme_errors`, `profile_errors`).
- `--prune-config` ([prune.rs](../../../src/config/edit/prune.rs)) ne traite que `config.toml` et `keybindings.toml`, à partir de `UnknownConfigKey`. Les tableaux en sont exclus (règles d'ouverture, motifs de hints).
- Les clés inconnues sont émises par plusieurs lecteurs : [reader.rs](../../../src/config/reader.rs), [ai.rs](../../../src/config/ai.rs), [profiles.rs](../../../src/config/profiles.rs), [triggers.rs](../../../src/config/triggers.rs), [theme/mod.rs](../../../src/theme/mod.rs). Tous produisent un `ConfigError` avec `kind == UnknownKey`, `file` et `key`.

## Bandeau

- `Banner` reçoit un ton : `Error` (défaut) ou `Info`.
- `config_errors` rend `Info` quand **toutes** les erreurs sont `UnknownKey`, avec le texte « `config.toml:12: unknown key `x`, ignored` » (et « (+N more) »), et les actions **Voir** et **×**. Sinon, rien ne change.
- Couleurs : `FrameBanner` les porte par bandeau. Le ton `Info` utilise `palette_background` et `palette_text`, déjà définies par tous les thèmes.
  - Écarté : de nouvelles clés `banner_info_*`, à ajouter à chaque thème, à l'éditeur de thème et aux docs pour le même rendu.
- Clics (`geometry.rs`) : ton `Error`, tout clic ferme (inchangé). Ton `Info`, **Voir** pose `settings_requested = Some(SettingsRequest::Open)` et ferme, **×** ferme, le reste du bandeau ne fait rien.

## Suppression

Nouvelle fonction dans `config/edit/` : `remove_unknown_key(file, key)`.

1. Choisir le lecteur d'après le fichier (`config.toml`, `keybindings.toml`, `triggers.toml`, `themes/*.toml`, `profiles/*.toml`) et relire le fichier : si la clé n'est plus signalée inconnue, ne rien écrire.
2. Découper `key` en segments, avec les guillemets et les index (`trigger[6].shout`).
3. Localiser l'élément dans un `toml_edit::Document` et retirer son texte avec `full_line_range`, `inline_entry_range` et `item_source_end` de `prune.rs`, ce qui garde commentaires et mise en forme.
4. Vérifier que le résultat se lit encore et que la clé a disparu, puis `write_atomic`.

- Les chemins doivent être sans ambiguïté : les lecteurs de thème, de triggers, de règles et de motifs construisent `ConfigError.key` avec `key_path` ([error.rs](../../../src/config/error.rs)), comme `Reader::unknown_key`. `Reader::unknown_key` découpe `section` sur les points : un nom de section contenant un point doit y passer en segments.
- Écarté : `DocumentMut::remove`, qui supprime aussi les commentaires attachés à la clé.
- Écarté : supprimer la ligne `ConfigError.line`, fausse si le fichier a changé ou si la valeur tient sur plusieurs lignes.
- `--prune-config` garde son périmètre actuel.

## Réglages

- `SettingsModel::unknown_keys` couvre `errors.config`, `errors.theme` et `errors.profiles`, et rend le fichier, la clé et la ligne.
- `file_problems` affiche « fichier, clé, ligne » et un bouton **Supprimer** par entrée, quelle que soit la section.
- `theme_errors` et `profile_errors` excluent `UnknownKey`, pour ne pas lister deux fois.
- `Edits` reçoit les suppressions, traitées par `SettingsTab::write` ([mod.rs](../../../src/settings/mod.rs)) : écriture, retrait de l'entrée du modèle, relecture de la configuration. Un échec passe par `write_failed`.
- Le watcher couvre déjà ces fichiers ([watcher.rs:232](../../../src/config/watcher.rs)) : le rechargement met à jour le bandeau.

## Hors périmètre

Les fichiers de layout et de snippets, dont les problèmes ne passent pas par ce bandeau.

## Tests

- `banner.rs` : ton `Info` si tout est inconnu, `Error` dès qu'une erreur est d'un autre type ; actions et clics.
- `scene.rs` : couleurs propres à chaque bandeau empilé.
- `remove_unknown_key` : chaque type de fichier, section entière, table en ligne, tableau (`trigger[n]`, règle d'ouverture), valeur sur plusieurs lignes, nom entre guillemets, commentaires conservés, clé disparue entre-temps.
- Réglages : liste avec fichier, bouton, pas de doublon avec les erreurs de thème et de profil.

## Documentation

`docs/{en,fr,es,de,it}/configuration.md` (bandeau et suppression depuis les réglages), liste **Features** des deux README à vérifier, changeset `change`.

## Découpage en tâches d'implémentation

- [#532](https://github.com/marmotz/graphene-term/issues/532) : suppression d'une clé inconnue, tous fichiers.
- [#533](https://github.com/marmotz/graphene-term/issues/533) : suppression depuis les réglages (dépend de #532).
- [#534](https://github.com/marmotz/graphene-term/issues/534) : bandeau neutre.
