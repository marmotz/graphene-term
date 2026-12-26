# Conception technique : identité auprès du bureau et des programmes

Voir [overview.md](overview.md). Trois changements indépendants.

## 1. Identifiant de la fenêtre (`app_id`, `WM_CLASS`)

### Existant

La seule fenêtre `winit` est créée dans `src/app/application.rs:286-331` (ordinaire et
terminal rapide), sans `with_name`. Dans `winit` 0.30.13 :

- Wayland : `app_id` n'est posé que si `with_name` est appelé
  (`platform_impl/linux/wayland/window/mod.rs:128`) ;
- X11 : sans `with_name`, la classe est déduite de `RESOURCE_NAME` ou du nom du binaire
  (`platform_impl/linux/x11/window.rs:388`).

`packaging/graphene.desktop` est installé sous ce nom par les paquets
(`scripts/package.sh`).

### Conception

Nouveau module `src/platform/app_id.rs` (famille `platform`) :

```rust
/// The identifier of the windows, the file name of the installed desktop entry.
pub const APP_ID: &str = if cfg!(debug_assertions) {
    "graphene-dev"
} else {
    "graphene"
};
```

Dans `application.rs`, sous `#[cfg(target_os = "linux")]`, après la construction des
attributs et pour les deux sortes de fenêtres :

```rust
attributes = WindowAttributesExtWayland::with_name(attributes, APP_ID, APP_ID);
```

- Les traits `WindowAttributesExtWayland` et `WindowAttributesExtX11` définissent chacun
  `with_name` et remplissent le même champ : un seul appel sert les deux protocoles. La
  syntaxe qualifiée évite l'ambiguïté avec le trait X11 déjà importé pour le type `Dock`.
- Conséquence : sur X11, `RESOURCE_NAME` ne change plus le nom d'instance. Accepté.
- `StartupWMClass` est inutile dans le `.desktop` : la classe est égale au nom du fichier.
- `cfg!(debug_assertions)` retenu plutôt que le canal de build (`GRAPHENE_CHANNEL`) : les
  préversions empaquetées sont du canal `dev` et doivent porter `graphene`.
- macOS n'est pas concerné.

## 2. `TERM_PROGRAM_VERSION`

Dans `src/terminal/mod.rs:585-589`, ajouter à la table `env`, à côté de `TERM_PROGRAM` :

```rust
("TERM_PROGRAM_VERSION".to_owned(), crate::VERSION.to_owned()),
```

- `crate::VERSION` (`src/lib.rs:37`) est la version du binaire, celle que portent les
  paquets : `X.Y.Z` en stable, `X.Y.Z-dev.<horodatage>` sinon. `CARGO_PKG_VERSION` est
  écarté : il ne distingue pas les préversions.
- La table sert aux panneaux locaux (`local_env`) comme à ceux du serveur
  (`remote_env`), et remplace la valeur héritée d'un terminal parent.
- `docs/dev/decisions.md:106` (section « Environment for the shell ») à compléter.

## 3. Réponse à XTVERSION

### Protocole

Requête `CSI > q` ou `CSI > 0 q`, réponse `DCS > | graphene(<version>) ST`, soit
`\x1bP>|graphene(0.9.0)\x1b\\`, avec `crate::VERSION`. Le nom reste `graphene` en debug,
comme `TERM_PROGRAM`.

### Existant

Ni `vte` 0.15 ni `alacritty_terminal` ne traitent `CSI > q`. La requête
`CSI ? 4 m` (modifyOtherKeys) a le même problème et fournit le modèle :

- `src/timeline/signals.rs` : `csi_event` la reconnaît et rend
  `Chunk::ModifyOtherKeysQuery` ;
- `src/terminal/pty.rs:110-114` : `process` ajoute la réponse à `Keyboard::replies`,
  écrite vers le PTY après la lecture (`OutputReader::parse`).

### Conception

- `signals.rs` : variantes `Chunk::VersionQuery` et `Event::VersionQuery` ;
  `csi_event` associe `(b'q', b">" | b">0")`. `CSI SP q` (forme du curseur) a un octet
  intermédiaire, déjà écarté par le scanner.
- `pty.rs` : dans `process`, ajouter la réponse à `keyboard.replies`. La documentation de
  `Keyboard` (« keyboard requests ») est élargie aux requêtes que `Term` n'implémente pas.
- `src/timeline/mod.rs:932` : ignorer la nouvelle variante.

Alternative écartée : la détecter dans `renderer/graphics/sequence.rs`, réservé aux
images.

### Conséquences vérifiées

- Panneaux tmux : les réponses sont abandonnées (`src/terminal/tmux/pane.rs:132`), tmux
  répond lui-même.
- Rejeu au rattachement d'une fenêtre : les réponses sont abandonnées
  (`src/mux/client.rs:705-711`), aucune réponse tardive n'est envoyée.
- Ordre : la réponse part du thread PTY, alors que la réponse DA1 d'`alacritty_terminal`
  passe par la boucle d'événements. Un programme qui envoie XTVERSION puis DA1 comme
  butée (usage courant) reçoit donc bien la version en premier. L'ordre inverse n'est pas
  garanti ; accepté, comme pour les requêtes déjà traitées par ce chemin.

## Tests

- `src/platform/app_id/tests.rs` : `APP_ID` vaut `graphene-dev` en debug ; le nom du
  `.desktop` de `packaging/` et sa clé `Icon` valent `graphene`, l'identifiant de release.
  La pose sur la fenêtre n'est pas testable sans serveur graphique.
- Environnement : un test de `src/terminal/tests.rs` sur la variable vue par le programme
  lancé.
- `src/timeline/signals` : les deux formes reconnues, y compris coupées entre deux
  lectures ; `CSI SP q` et `CSI > 1 q` ignorées.
- `src/terminal/pty/tests.rs` : la réponse exacte renvoyée par `parse`.

Vérification manuelle : sur un bureau Wayland, icône et regroupement dans le dock (le
défaut n'est aujourd'hui que déduit du code) ; sur X11, `xprop WM_CLASS`.

## Documentation

- `docs/<lang>/getting-started.md` (cinq langues) : comment un programme reconnaît
  Graphene (`TERM_PROGRAM`, `TERM_PROGRAM_VERSION`, XTVERSION).
- `docs/dev/architecture.md` (**Modules**) : `app_id` dans la famille `platform`.
- `docs/dev/decisions.md` : variables d'environnement, identifiant de fenêtre.
- Changesets de type `fix` : icône et regroupement sur le bureau ; version annoncée aux
  programmes.
- Aucune clé de configuration, donc rien dans la fenêtre des réglages.

## Découpage en tâches d'implémentation

- [#543](https://github.com/marmotz/graphene-term/issues/543) : identifiant de fenêtre (`app_id`, `WM_CLASS`).
- [#544](https://github.com/marmotz/graphene-term/issues/544) : `TERM_PROGRAM_VERSION`.
- [#545](https://github.com/marmotz/graphene-term/issues/545) : réponse à XTVERSION (dépend de #544).
