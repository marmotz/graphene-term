# Stale `allow(dead_code)` attributes : conception technique

Voir [overview.md](overview.md) pour les décisions produit.

Les numéros de ligne correspondent au commit `de72218`.

## État actuel

Chaque attribut a été retiré, ou remplacé par `expect(dead_code)`, dans une copie du
dépôt, puis `cargo clippy --all-targets --locked` lancé sous Linux.

| Attribut | Pourquoi il est inutile |
|---|---|
| [`src/chrome/mod.rs:5`](../../../src/chrome/mod.rs), module `context_menu` | Menu ouvert par `src/app/overlays.rs` ; masque les 4 éléments morts ci-dessous |
| [`src/chrome/scene.rs:71`](../../../src/chrome/scene.rs), `Overlay::Menu` | Variante construite en production |
| [`src/i18n.rs:462-476`](../../../src/i18n.rs), 7 variantes de `Msg` | Construites par `pane_menu`, `tab_menu` et `themes` |
| [`src/config/mod.rs:78`](../../../src/config/mod.rs), `Config::updates` | Lu par `src/app/application.rs:549-550` et `:647` |
| [`src/mux/journal.rs:116`](../../../src/mux/journal.rs), `Journal::len` | Lu par `src/mux/server/mod.rs:877` (`journal_len`) |
| [`src/pty.rs:326-329`](../../../src/pty.rs), `OutputReader::received` | `OutputReader` est réexporté par `graphene::bench` (`src/lib.rs`) : méthode publique, jamais signalée |

Éléments morts de [`src/chrome/context_menu.rs`](../../../src/chrome/context_menu.rs),
utilisés seulement par les tests :

| Élément | Ligne |
|---|---|
| Champ `MenuContext::active_theme` | 67 |
| `MenuLevel::MAIN` | 271 |
| `ContextMenu::from_context` | 320 |
| `ContextMenu::submenu_open` | 337 |

`MenuContext::active_theme` est rempli en production (`src/app/overlays.rs:264` et
`:293`) mais lu uniquement par `from_context`. Le thème actif parvient au menu par
`open_menu` (`src/app/overlays.rs:302-304`), qui appelle `with_active_theme`.

## Conception

### 1. Retirer les 12 attributs

Supprimer les attributs du premier tableau, avec les commentaires qui les justifient.
Dans `src/mux/journal.rs`, le commentaire « Read by the tests; the server only replays
and appends. » disparaît au-dessus de `len` seulement : `is_empty`, réellement réservé
aux tests, garde le sien et son `cfg_attr(not(test), allow(dead_code))`.

### 2. Supprimer le code mort

- `context_menu.rs` : retirer les quatre éléments, y compris le bloc `impl MenuLevel`
  devenu vide.
- `overlays.rs` : retirer `active_theme` des deux `MenuContext`, et les variables
  locales des lignes 248 et 278. Celle de `open_menu` (ligne 302) reste.

### 3. Adapter les tests

| Avant | Après |
|---|---|
| `MenuLevel::MAIN` (`context_menu.rs`, `scene.rs:2001`) | `MenuLevel(0)` |
| `assert!(menu.submenu_open())` | `assert_eq!(menu.depth(), 1)` |
| `assert!(!menu.submenu_open())` | `assert_eq!(menu.depth(), 0)` |
| `ContextMenu::from_context(anchor, items, &context)` (`context_menu.rs:1335`) | `ContextMenu::new(anchor, items).with_active_theme("Dark")` |
| `active_theme: "Dark"` dans le helper `context()` (`context_menu.rs:859`) | supprimé |

Aucun test n'est supprimé. `active_theme_is_marked_and_hits_can_be_chosen` couvre
désormais le chemin emprunté en production. Aucun test nouveau : le comportement ne
change pas, et c'est clippy qui vérifie l'absence de code mort.

### 4. Règle dans `AGENTS.md`

Nouvelle section à la fin du fichier :

```markdown
## Dead code

- Code waiting for its integration carries `#[expect(dead_code, reason = "...")]` on the
  item itself, never on a whole module: the compiler warns once the attribute is useless.
- `allow(dead_code)` is only for code used in some builds and not in others (platform,
  tests), inside a `cfg_attr` naming the builds where it is unused.
```

La seconde puce est nécessaire : `expect` échouerait sur plusieurs attributs conditionnés
par plateforme. Par exemple, `macos_key_code` (`src/hotkey/mod.rs:392`) est mort dans la
bibliothèque sous Linux, mais utilisé par ses tests sous Linux.

## Alternatives écartées

- **Brancher `from_context`** : `open_menu` reçoit les entrées sans leur contexte et
  sert les deux menus. Il faudrait lui transmettre le contexte pour un résultat identique.
- **Garder les éléments sous `cfg(test)`** : les tests passeraient par une API que la
  production n'utilise pas.
- **Lint `clippy::allow_attributes`** : il vise tous les `#[allow]`, que
  [cargo-lints-section](../cargo-lints-section/overview.md) met hors périmètre.
- **Convertir les `cfg_attr(..., allow(dead_code))` restants en `expect`** : échoue dans
  les builds de test, voir ci-dessus.

## Conséquences vérifiées

Conception appliquée dans une copie du dépôt (sections 1 à 3), sous Linux :

- `cargo clippy --all-targets --locked -- -D warnings` : aucun avertissement ;
- tests de `context_menu`, `chrome::scene`, `journal` et `pty` : 104 réussis, 0 échec.
  La suite complète n'a pas été lancée.

macOS n'a pas été vérifié en local : le job CI `check-macos` lance le même clippy et
tranchera.

Aucun changement visible par l'utilisateur : ni `docs/`, ni les README, ni
`config.default.toml` ne sont concernés.

## Découpage en tâches d'implémentation

1. Retirer les attributs périmés et le code mort, ajouter la règle (§1 à §4), avant #292 :
   [#302](https://github.com/marmotz/graphene-term/issues/302)
