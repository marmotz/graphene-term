# Raccourcis `Cmd` sur macOS : conception technique

Voir [overview.md](overview.md).

## État actuel

- Une seule table, `DEFAULTS` ([keybindings.rs:101](../../../src/input/keybindings.rs)),
  commune à Linux et macOS. `Super` est déjà lu et correspond à `Cmd`.
- `Shortcut::label` (`keybindings.rs:352`) sert à l'affichage **et** à l'écriture de
  `keybindings.toml` (`settings/view/shortcuts.rs:210`, `settings/model.rs:2032`).
- Les chiffres sont lus sur la touche physique avec `Alt` ou `Ctrl+Shift` seulement
  (`keybindings.rs:1395`, `1457`).
- Les champs de texte testent `Ctrl` (`input/line_edit.rs:106`, `238`), l'éditeur au
  prompt aussi (`input/input_editor.rs:193`), tout comme les touches listées par
  l'antisèche (`help/shortcuts.rs:119`).
- La souris teste `Ctrl` : liens (`terminal/links.rs:229`, `255`), sélection en bloc
  (`search/selection.rs:62`, `77`), zoom à la molette (`app/pointer.rs`).
- winit 0.30.13 installe un menu d'application (À propos, Services, `⌘H`, `⌥⌘H`, `⌘Q`).
  `⌘Q` y appelle `terminate:`, ce qui contourne la confirmation de
  `request_close` (`app/keyboard.rs:53`).

## Choix

### Plateforme en paramètre

Un type `Platform { Linux, Mac }` dans le module `input`, avec `Platform::current()`.
La table par défaut, le libellé affiché, l'éditeur, les champs et la souris le reçoivent.
Les deux comportements sont ainsi testés sur Linux, et la CI macOS (`ci.yml`,
`check-macos`) les vérifie en natif.

Écarté : des `#[cfg(target_os = "macos")]`, qui rendent la table Mac non testable hors
Mac.

### Table par défaut Mac

Une seconde table `MAC_DEFAULTS`, lue par `Keybindings::build`, `default_action` et
`defaults()`. Les fichiers de l'utilisateur s'appliquent par-dessus, sans migration : une
ligne `"Ctrl+..." = "none"` devient sans effet, une ligne qui ajoute un raccourci reste
valable.

| Action | Mac |
|---|---|
| Copier / coller | `⌘C` / `⌘V` (+ touches `Copy`, `Paste`, `⇧Insert`) |
| Indices | `⇧⌘Space` |
| Défilement | `⇧PageUp/PageDown/Home/End` (inchangé) |
| Police +, -, défaut, défaut partout | `⌘=` `⌘+`, `⌘-` `⌘_`, `⌘0`, `⇧⌘0` |
| Bloc précédent / suivant | `⇧⌘↑` / `⇧⌘↓` |
| Signet précédent / suivant / liste | `⌥⇧⌘↑` / `⌥⇧⌘↓` / `⌥⌘B` |
| Copier commande / sortie, exporter | `⌥⌘C`, `⌥⌘O`, `⌥⌘S` |
| Replier, tout replier | `⇧⌘Z`, `⌥⌘Z` |
| Marquer, vue structurée | `⇧⌘M`, `⇧⌘J` |
| Recherche | `⌘F` |
| Diviser à droite / en bas | `⌘D` / `⇧⌘D` |
| Fermer le panneau / l'onglet | `⌘W` / `⌥⌘W` |
| Focus / redimensionner un panneau | `⌥⌘flèches` / `⌃⌘flèches` |
| Panneau suivant / précédent | `⌘]` / `⌘[` |
| Zoom, diffusion | `⇧⌘Enter`, `⌥⌘I` |
| Nouvel onglet | `⌘T` |
| Onglet suivant / précédent | `⇧⌘]` / `⇧⌘[`, `⌃Tab` / `⌃⇧Tab` |
| Onglet 1 à 9 | `⌘1` à `⌘9` |
| Palette, snippets, assistant | `⇧⌘P`, `⇧⌘S`, `⇧⌘A` |
| Réglages, aide, antisèche, quitter | `⌘,`, `⇧⌘F1`, `⌘?`, `⌘Q` |

`⌃⌘flèches` et `⌃Tab` sont les deux écarts à « `Cmd+Shift` ou `Cmd+Option` » : ce sont
les usages d'iTerm2 et des onglets Mac.

### Résolution des touches sur Mac

- `by_physical_digit` accepte aussi `Super` (`⌘1` et `⌘0` sur AZERTY).
- Avec `Option`, la touche logique est un caractère composé : la comparaison se fait sur
  la touche sans modificateurs (`KeyInput::unmodified`), avant le repli sur la position
  physique, qui supposerait un clavier US.
- `{` / `}` : lier `⌘{` `⌘}` (`Shift` est ignoré pour un symbole). La touche que winit
  livre avec `⌘⇧]` est à vérifier sur un Mac ; au besoin, lier aussi la forme `Shift+]`.

### Écriture et affichage

- `"Cmd"` est un alias de `"Super"` à la lecture, sur toutes les plateformes.
- `Shortcut::label` reste la forme du fichier (`Cmd+Shift+T` sur Mac, `Super+...`
  ailleurs).
- Nouvelle méthode `Shortcut::display` : symboles `⌃⌥⇧⌘` et flèches sur Mac, `label`
  ailleurs. Elle sert à la palette, aux réglages, à l'aide des touches, à l'antisèche et
  aux menus. La recherche de l'antisèche et des réglages accepte les deux formes.
- Un test vérifie que les polices d'egui et du rendu ont les glyphes `⌘⌥⌃⇧`.

### Champs de texte et éditeur au prompt (Mac)

| Touches | Effet |
|---|---|
| `⌘A` `⌘C` `⌘X` `⌘V` | tout sélectionner, copier, couper, coller (éditeur : `⌘A` seul, le reste vient des actions) |
| `⌥←` / `⌥→` | mot |
| `⌘←` / `⌘→` | début / fin de ligne |
| `⌘↑` / `⌘↓` | début / fin du texte |
| les mêmes avec `⇧` | étendre la sélection |
| `⌥Backspace` / `⌥Delete` | effacer un mot |

`⌃A`, `⌃←`, etc. ne sont plus interceptés et vont au shell. `⌘Backspace` (effacer
jusqu'au début de ligne) n'est pas inclus : il demanderait une nouvelle séquence privée
dans les trois scripts d'intégration.

Dans l'éditeur au prompt, `⇧⌘↑` / `⇧⌘↓` n'étendent pas la sélection : elles gardent la
navigation entre blocs de la table Mac.

### Souris (Mac)

`Cmd` remplace `Ctrl` pour l'ouverture d'un lien quand le programme capture la souris et
pour le zoom à la molette. La sélection en bloc passe sur `Option`, qui ne doit alors
plus déclencher le clic `Alt` de placement du curseur sur le même geste (à vérifier dans
`app/pointer.rs`). Le codage des clics envoyés au programme (`input/mouse.rs`) ne change
pas.

### Menu macOS

On garde le menu de winit. Au démarrage (fenêtre normale et terminal rapide), l'entrée
Quitter perd son `⌘Q` et son action `terminate:` est remplacée par une cible qui envoie
un `UserEvent` menant à `request_close(Target::Window)`. `⌘Q` passe alors par la table de
raccourcis, donc respecte la configuration. Le code va dans `platform/`.

`⌘H` et `⌥⌘H` restent au menu : un raccourci utilisateur sur ces touches ne se déclenche
pas. La fermeture demandée par le Dock ou la déconnexion est inchangée (hors périmètre).

Écarté : `with_default_menu(false)`, qui fait perdre À propos, Services et Masquer.

## Conséquences

- Les tests qui supposent `Ctrl` doivent fixer `Platform::Linux`, sinon la CI macOS
  échoue.
- `docs/*/keybindings.md` annonce « the same shortcuts » (cinq langues) : à remplacer par
  les deux tables ; même relecture pour les autres pages du guide, `README.md`,
  `README.fr.md` et `docs/dev/architecture.md`.
- Les commentaires du `keybindings.toml` généré suivent la table de la plateforme.
- Changeset de type `breaking` : les utilisateurs Mac doivent changer leurs habitudes.

## Découpage en tâches d'implémentation

- [#581](https://github.com/marmotz/graphene-term/issues/581) Default Cmd shortcuts on macOS
- [#582](https://github.com/marmotz/graphene-term/issues/582) Show macOS shortcut symbols (après #581)
- [#583](https://github.com/marmotz/graphene-term/issues/583) macOS editing keys in text fields and at the prompt (après #581)
- [#584](https://github.com/marmotz/graphene-term/issues/584) Use Cmd and Option for mouse gestures on macOS (après #581)
- [#585](https://github.com/marmotz/graphene-term/issues/585) Ask before quitting from the macOS application menu (après #581)
