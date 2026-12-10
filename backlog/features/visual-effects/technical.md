# Conception technique : effets visuels

Voir [overview.md](overview.md).

## Existant

- Le curseur est dessiné par `scene::build` (`src/renderer/scene.rs:563`) en rects `over` : un rect pour le faisceau et le souligné, quatre pour le bloc creux. Le bloc plein est cuit dans les couleurs de la cellule par `Frame::capture`. La trame ne porte que la cellule (`FrameCursor`, ligne, colonne, forme, couleur).
- Le clignotement est `CursorBlink` (`src/renderer/cursor_blink.rs`), mis à jour par `Session::blink` (`src/app/refresh.rs:301`) qui renvoie une échéance. `Session::reset_blink` (`refresh.rs:315`) est appelé à chaque frappe ou collage. La phase entre dans `FrameKey::cursor_visible` (`src/app/redraw.rs:214`) : la trame d'un panneau n'est recapturée que si sa clé change.
- Les échéances des sous-systèmes sont réunies par `earliest(...)` dans `about_to_wait` (`src/app/application.rs:835`), qui règle `ControlFlow::WaitUntil`. Aucune échéance : `ControlFlow::Wait`, zéro réveil.
- `Layers::draw` (`src/renderer/mod.rs:256`) enregistre une passe : effacement, par panneau (scissor) rects `under`, images, glyphes, rects `over`, puis interface, bannière, `content` (egui, passe propre), overlay. Les deux chemins de présentation (surface, `render_surface`, et X11 hors écran, `render_x11`, `mod.rs:~870`) appellent le même `draw`, comme `Headless`.
- Les rects ont déjà des formes SDF (`rect.wgsl`, `Shape::Scanlines`, `rects.rs:49`). L'easter egg du thème vert CRT s'en sert : `easter_eggs::shows_scanlines(name)` (`src/easter_eggs/mod.rs:16`) est lu au démarrage (`application.rs:346`), au changement de thème (`application.rs:633`) et à l'aperçu dans le menu (`overlays.rs:426`, avec restauration `saved_scanlines`), et `Renderer::set_scanlines` pose le drapeau `Layers::scanlines` (`mod.rs:99`) qui ajoute un rect par panneau (`mod.rs:102-112`, `195`). Un rect ne peut pas être un quadrilatère quelconque (traînée).
- Les erreurs de configuration vont dans la bannière (`LoadErrors`, `src/app/hotkey.rs:54`, `Banner::config_errors`).
- Le watcher de configuration (`src/config/watcher.rs:61`) observe le dossier de config et celui des thèmes (`watcher.rs:68`), en `NonRecursive`, une rafale = un `UserEvent::ConfigChanged`.
- `frame_interval(millihertz)` (`mod.rs`) donne la période d'écran.

## Vue d'ensemble

```
config [effects] ─► EffectsConfig ─► Effects (app) : état d'animation + deadline
 frappe / déplacement du curseur ─►   │ uniforms par trame (temps, curseur, bloc, dernière frappe)
                                      ▼
Renderer : passes existantes ─► [effet de fenêtre : lit la scène, écrit] ─► [effet de curseur : par-dessus]
```

Un emplacement (`cursor`, `window`) tient un effet : intégré (WGSL embarqué avec `include_str!`) ou fichier de l'utilisateur. Les effets intégrés et les fichiers utilisateur passent par le **même contrat WGSL** : les effets intégrés servent d'exemples et de tests du contrat.

## Contrat des shaders

Un shader est un fragment WGSL plein rectangle avec le vertex shader commun (`effect.wgsl`, deux triangles). Il reçoit un uniform `Effect` :

| Champ | Contenu |
|---|---|
| `resolution` | taille de la zone peinte en pixels |
| `time` | secondes depuis l'activation de l'effet |
| `cursor`, `previous_cursor` | rect du curseur (x, y, largeur, hauteur) en pixels de la zone, position courante et précédente |
| `cursor_color` | couleur du curseur |
| `cursor_changed` | secondes depuis le dernier déplacement du curseur |
| `last_key` | secondes depuis la dernière frappe |
| `block` | rect du bloc live du panneau actif (le panneau entier sans bloc) |
| `reduced_motion` | 1 quand les animations sont coupées |

- **Emplacement `cursor`** : peint par-dessus la scène avec fusion alpha, dans le scissor du panneau actif. Il n'échantillonne rien. Le fragment renvoie une couleur prémultipliée.
- **Emplacement `window`** : échantillonne la scène (`texture_2d` + sampler au binding 1) et renvoie la couleur finale du pixel.
- Un fichier utilisateur définit `fn effect(uv: vec2<f32>, ...) -> vec4<f32>` ; le code commun (uniform, vertex, entrée `fs_main`) est préfixé par l'application avant compilation. Le préfixe est documenté et versionné (`docs/<lang>/effects.md`).

## Effets de curseur

Alternatives pour la traînée : des rects (insuffisant, pas de quadrilatère), ou un shader SDF dans le fragment qui calcule une capsule entre `previous_cursor` et `cursor` avec un fondu dans le temps. **Retenu : le shader SDF**, qui sert aussi aux utilisateurs.

- Intégrés : `trail` (quadrilatère dont les quatre coins suivent à des vitesses différentes, façon Kitty), `glide` (le curseur glisse de `previous_cursor` à `cursor`, ease-out), `fade` (clignotement en fondu, actif même si le curseur ne clignote pas). `laser` et `lightning` ont été retirés après essai.
- `glide` et `fade` dessinent le curseur eux-mêmes : tant que l'effet est actif, `scene::build` n'émet plus le rect du curseur (nouveau paramètre) et le shader le remplace. Le bloc plein cuit dans la cellule reste, le shader peint la forme glissante par-dessus. `trail` s'ajoute au curseur existant.
- `fade` remplace le tout ou rien : `CursorBlink` fournit la phase, l'effet l'adoucit. Le `FrameKey` ne change pas (la phase reste dans la clé), l'effet n'est pas recapturé.

### État d'animation (`src/renderer/effects/state.rs`, pur)

`EffectClock` garde : dernière cellule et rect du curseur, `previous_cursor`, instants du dernier déplacement et de la dernière frappe, début de l'effet. `update(now, cursor_rect, typed) -> Option<Instant>` renvoie l'échéance : une période d'écran tant qu'une animation tourne (durée finie par effet, 250 ms pour `trail`, 400 ms pour `laser`...), `None` ensuite, zéro réveil au repos. Les frappes sont signalées par `Session::reset_blink` (déjà appelé à chaque frappe ou collage), le déplacement par comparaison du rect.

`Effects::tick(now)` s'ajoute à `about_to_wait` avec `earliest`. `animated = true` d'un shader utilisateur fixe l'échéance à `now + frame_interval` en continu.

## Effet de fenêtre

Il lit la scène : le rendu passe par deux textures intermédiaires **seulement quand un effet de fenêtre est actif** (`Layers::draw` inchangé sinon, aucun coût au repos).

```
Passe A  (vers texture A)   : effacement, panneaux, [interface, bannière, content selon la zone]
Passe E  (A ─► texture B)   : effet, restreint à la zone ; hors zone, copie de A
Passes suivantes (sur B)    : le reste jusqu'à l'overlay
Passe F  (B ─► vue finale)  : copie plein écran
```

Zone, réglée par `effects.window_scope` :

| Valeur | Zone de l'effet | Moment |
|---|---|---|
| `terminal` (défaut) | les rects des grilles (scissors des panneaux) | après les panneaux |
| `interface` | les panneaux et l'interface | avant l'overlay et `content` |
| `window` | toute la fenêtre | à la fin, après l'overlay |

- Le shader reçoit `resolution` de la zone.
- `crt` : lignes de balayage, légère courbure et vignettage, mélange RVB ; statique par défaut (pas de redessin continu), sauf scintillement léger quand `animated` est vrai pour l'effet utilisateur.
- Textures A et B au format de la surface, créées et recréées au redimensionnement (`Renderer::resize`). Avec un fond transparent (`alpha_mode`), la copie conserve l'alpha prémultiplié.
- Alternative écartée : un seul passage avec lecture de la cible. Impossible en wgpu (lecture et écriture de la même texture dans une passe).
- Alternative écartée : `copy_texture_to_texture` en fin de rendu. La texture de la surface n'a pas toujours `COPY_DST`, la passe F est portable.

## Easter egg du thème CRT vert

Le thème caché utilise l'effet intégré `crt` au lieu des rects `Scanlines`, qui sont supprimés.

- `easter_eggs::shows_scanlines` devient `easter_eggs::window_effect(name) -> Option<BuiltinEffect>` (`Some(Crt)` pour le thème caché). Aucune écriture dans la config de l'utilisateur : l'effet suit le thème actif.
- `Renderer::set_scanlines` et `scanlines()` deviennent `set_theme_effect(Option<BuiltinEffect>)` ; `Layers::scanlines`, `with_scanlines` (`mod.rs:102`), `RectInstance::scanlines`, `Shape::Scanlines`, `SHAPE_SCANLINES` de `rect.wgsl` et leur test (`rects.rs:408`) sont supprimés.
- Priorité : l'emplacement `window` vaut `effects.window` quand il n'est pas `off`, sinon l'effet du thème, sinon rien. Un effet choisi par l'utilisateur l'emporte donc sur le thème. La zone du thème est celle de `effects.window_scope` (`terminal` par défaut, soit l'étendue des anciennes lignes de balayage).
- Aperçu dans le menu des thèmes (`sync_menu_theme`, `overlays.rs:421`) : l'effet est posé à l'aperçu et restauré avec la palette (`saved_scanlines` devient `saved_effect`).
- L'effet du thème ignore `reduced_motion` quand il est statique, et ne demande aucun redessin continu.
- Ce remplacement fait partie de la tâche livrant `crt` (le dernier de l'ordre de livraison) : le thème garde ses lignes de balayage actuelles jusque-là.

## Compilation, rechargement, erreurs

- `effects::shader::compile(device, source) -> Result<Pipeline, String>` : le module WGSL est validé avec `Device::push_error_scope` ; le message d'erreur (naga) est conservé avec la ligne décalée du préfixe retiré.
- Chargement : les chemins sont relatifs au dossier de config (`~` accepté, comme les autres chemins de la config). Le dossier `shaders/` de la config est surveillé par le watcher, au même titre que `themes/` (`watcher.rs:68`) ; un fichier hors de ce dossier est relu à chaque `ConfigChanged` seulement.
- Erreur (fichier absent, WGSL invalide, contrat non respecté) : l'emplacement revient à « sans effet », le dernier pipeline valide n'est pas conservé (comportement prévisible). Le message va dans `LoadErrors` (bannière, clé `effects.cursor` ou `effects.window`, avec la ligne WGSL) et dans le journal en `warn`.
- `reduced_motion = true` : aucun effet de curseur n'anime (`glide` saute, `trail`, `laser`, `lightning`, `fade` ne peignent rien) ; les effets de fenêtre statiques (`crt`) restent, les animés cessent d'animer. Sans focus, `Effects::tick` ne renvoie aucune échéance et rien n'est peint par les effets de curseur.

## Configuration

```toml
[effects]
# cursor = "off"         # off, trail, glide, fade, laser, lightning, or a .wgsl path
# window = "off"         # off, crt, or a .wgsl path
# window_scope = "terminal"   # terminal, interface, window
# animated = false       # user shaders only: redraw continuously
# reduced_motion = false
```

- `EffectsConfig` dans `src/config/values.rs` ; section ajoutée à `Config::parse_with_unknown_keys` (`src/config/mod.rs:205`) et à `read_section_key` (`src/config/reader.rs`). Un nom inconnu qui ne finit pas par `.wgsl` est une erreur (avec la liste des valeurs) et vaut `off`.
- `animated` s'applique aux deux emplacements quand ils portent un fichier utilisateur ; sans fichier utilisateur, il est ignoré.
- Rechargement à chaud : changer `cursor` ou `window` recrée le pipeline ; changer `window_scope` ne recompile rien.
- `config.default.toml` documente les clés.

## Fenêtre des réglages

- `Section::Effects` après `Section::Cursor` (`SECTION_KEYS`, `src/settings/model.rs:144`).
- Deux listes de choix (`cursor`, `window`) avec les effets intégrés et « Fichier… » qui ouvre un champ chemin, la zone sous la liste de fenêtre (désactivée quand `window` vaut `off`), puis deux interrupteurs avec leur libellé (`animated`, `reduced_motion`). Une aide courte en petit renvoie à la page du guide.
- Textes dans tous les fichiers de `i18n/`.

## Modules

- `renderer::effects` (famille `renderer`) : `state` (horloge, pur), `shader` (préfixe, compilation), `pass` (pipelines et textures), `builtin/*.wgsl` (effets intégrés). La section **Modules** de `docs/dev/architecture.md` est mise à jour.
- `app::effects` : `Effects`, `tick`, signalements de frappe et de déplacement.
- `docs/dev/architecture.md` : **Rendering pipeline** (passes A/E/F), **Threads** (watcher, dossier `shaders/`) ; `docs/dev/decisions.md` (deux emplacements, contrat commun).

## Tests

- `EffectClock` : échéance pendant et après une animation, zéro réveil au repos, frappe, déplacement, `reduced_motion`, perte du focus.
- Thème caché : `window_effect` ne rend `Some(Crt)` que pour lui ; l'effet de l'utilisateur l'emporte ; l'aperçu du menu pose puis restaure l'effet ; plus aucun rect `Scanlines` (les tests de `rects.rs` migrent vers le rendu de `crt`).
- `scene::build` : le rect du curseur absent quand `glide` ou `fade` est actif, présent sinon.
- Rendu hors écran (`Headless`) : chaque effet intégré se compile avec le préfixe ; `trail` peint entre l'ancienne et la nouvelle cellule ; `crt` modifie les pixels dans la zone et laisse les autres intacts pour chacune des trois zones ; sans effet de fenêtre, rendu identique au rendu actuel (octet pour octet).
- Compilation : un WGSL invalide donne une erreur avec la bonne ligne, un fichier absent aussi ; l'emplacement retombe sur « sans effet ».
- Configuration et réglages : lecture, erreurs, écriture, disposition.

## Documentation

- `docs/en`, `docs/fr`, `docs/es`, `docs/de`, `docs/it` : nouvelle page `effects.md` (effets intégrés, zones, contrat des shaders, exemple), `configuration.md` (`[effects]`), index et liste `pages!` de `src/help/guide.rs`.
- `README.md` et `README.fr.md` : fonctionnalités, et la ligne de comparaison après vérification de Kitty et Ghostty (traînée, shaders) et des autres terminaux, sans deviner.
- Les pages qui décrivent le thème caché (`themes.md` si elle le mentionne) disent qu'il utilise l'effet `crt`.
- `config.default.toml`, `docs/dev/`, un changeset `feature`.

## Découpage en tâches d'implémentation

- [#468](https://github.com/marmotz/graphene-term/issues/468) : Configuration `[effects]`
- [#469](https://github.com/marmotz/graphene-term/issues/469) : Moteur d'effets de curseur et effet trail
- [#470](https://github.com/marmotz/graphene-term/issues/470) : Effets de curseur glide et fade
- [#471](https://github.com/marmotz/graphene-term/issues/471) : Réglages des effets
- [#472](https://github.com/marmotz/graphene-term/issues/472) : Shaders utilisateur pour le curseur
- [#473](https://github.com/marmotz/graphene-term/issues/473) : Effets à la frappe laser et lightning
- [#474](https://github.com/marmotz/graphene-term/issues/474) : Effet de fenêtre crt et thème CRT vert
