[English](../en/effects.md) · [Español](../es/effects.md) · [Deutsch](../de/effects.md) · [Italiano](../it/effects.md)

# Effets visuels

Graphene peut animer le curseur de texte et changer l'aspect de la fenêtre. Les effets sont désactivés par défaut : le
terminal dessine alors exactement comme sans eux et ne se réveille jamais pour eux.

Les effets se choisissent aussi dans l'[onglet des paramètres](configuration.md#onglet-des-paramètres), section
**Effets** : les deux listes proposent les effets intégrés et **Fichier…** pour votre shader.

## Effets de curseur

Choisissez un effet avec `cursor` dans la section [`[effects]`](configuration.md#effects) :

```toml
[effects]
cursor = "trail"
```

| Valeur    | Effet |
|-----------|-------|
| `"off"`   | Aucun effet (par défaut). |
| `"trail"` | Une traînée suit le curseur quand il se déplace, et s'efface en un quart de seconde. Elle prend la couleur du curseur. |
| `"glide"` | Le curseur glisse jusqu'à sa nouvelle place au lieu d'y sauter. Un curseur bloc s'affiche aussitôt, rejoint par un bloc qui glisse. |
| `"fade"`  | Un curseur clignotant s'efface et réapparaît en fondu au lieu de s'éteindre et de s'allumer. Aucune différence quand le curseur ne clignote pas. |
| `"laser"` | Des éclairs façon manga jaillissent du curseur à chaque frappe ou collage, pendant 0,4 s, dans la couleur du curseur. |
| `"lightning"` | À chaque frappe ou collage, des éclairs courent sur le contour du bloc de commande en cours (de tout le panneau hors de tout bloc), pendant 0,4 s. |

L'effet n'est dessiné que dans le panneau actif, par-dessus son texte et sous les
dialogues. Il s'arrête quand la fenêtre n'a pas le focus.

## Votre propre shader

`cursor` accepte aussi le chemin d'un fichier [WGSL](https://www.w3.org/TR/WGSL/) finissant
par `.wgsl`. Un chemin relatif part du dossier de configuration, et `~` désigne votre dossier
personnel :

```toml
[effects]
cursor = "shaders/glow.wgsl"
```

Le fichier définit une fonction, `fn effect(uv: vec2<f32>) -> vec4<f32>`. Graphene l'appelle
pour chaque pixel du panneau actif, `uv` allant de `(0, 0)` en haut à gauche à `(1, 1)`. Elle
renvoie une couleur à alpha prémultiplié, fusionnée par-dessus le panneau : `vec4<f32>(0.0)`
laisse le pixel tel quel. Un shader s'ajoute au curseur, il ne le remplace pas.

Graphene place l'uniform `fx` avant votre code. Les rectangles sont `(x, y, largeur, hauteur)` en pixels du panneau.

| Champ | Contenu |
|---|---|
| `resolution: vec2<f32>` | taille du panneau |
| `time: f32` | secondes depuis l'activation de l'effet |
| `cursor`, `previous_cursor: vec4<f32>` | cellule du curseur, actuelle et avant son dernier déplacement |
| `cursor_color: vec4<f32>` | couleur du curseur |
| `cursor_style: f32` | `0` bloc, `1` faisceau, `2` souligné, `3` bloc creux |
| `cursor_opacity: f32` | part du curseur visible selon son clignotement, de `0` à `1` |
| `cursor_changed: f32` | secondes depuis le dernier déplacement du curseur |
| `last_key: f32` | secondes depuis la dernière frappe ou le dernier collage |
| `block: vec4<f32>` | le bloc de commande en cours (tout le panneau hors de tout bloc) |
| `reduced_motion: f32` | `1` quand les animations sont coupées (un shader de curseur n'est alors pas peint) |

Cet exemple, enregistré dans `shaders/glow.wgsl`, fait un halo qui s'éteint après chaque frappe :

```wgsl
// A halo around the cursor after each key.
fn effect(uv: vec2<f32>) -> vec4<f32> {
    // The pixel, and its distance to the middle of the cursor.
    let pixel = uv * fx.resolution;
    let center = fx.cursor.xy + fx.cursor.zw * 0.5;
    let reach = fx.cursor.w * 3.0;
    let glow = max(0.0, 1.0 - distance(pixel, center) / reach);
    // Gone half a second after the key.
    let fade = max(0.0, 1.0 - fx.last_key / 0.5);
    let alpha = glow * fade * 0.5;
    return vec4<f32>(fx.cursor_color.rgb * alpha, alpha);
}
```

Le shader est redessiné quand il se passe quelque chose dans la fenêtre : une sortie, une
frappe, le clignotement du curseur. Un effet qui évolue avec le temps, comme l'exemple
ci-dessus, demande un redessin continu :

```toml
[effects]
cursor = "shaders/glow.wgsl"
animated = true
```

Les fichiers du dossier `shaders` du dossier de configuration sont rechargés dès que vous les
enregistrez. Un fichier placé ailleurs est relu quand `config.toml` change.

Quand le fichier est absent ou que le shader ne compile pas, aucun effet n'est utilisé et la
bannière de configuration en donne la raison, avec la ligne du fichier quand elle est connue.

## Effet de fenêtre

`window`, dans la même section, accepte `"off"` (par défaut), `"crt"` ou le chemin d'un fichier `.wgsl`. `"crt"` donne l'aspect d'un ancien écran cathodique : lignes de balayage, écran légèrement courbé, coins assombris et couleurs qui débordent les unes sur les autres. Rien n'y bouge. `window_scope` indique ce qu'il couvre :

```toml
[effects]
window = "crt"
window_scope = "terminal"
```

| `window_scope` | Ce que couvre l'effet |
|---|---|
| `"terminal"` | Les grilles du terminal, chaque panneau séparément (par défaut). |
| `"interface"` | Les panneaux, la barre d'onglets et la bannière, sous les dialogues et les réglages. |
| `"window"` | Toute la fenêtre. |

Un effet de fenêtre et un effet de curseur se combinent. Votre propre shader de fenêtre définit la même fonction `effect`, appelée pour chaque pixel de la zone couverte, et renvoie la couleur finale du pixel au lieu d'une couleur à fusionner. `sample_scene(uv)` lit ce que Graphene y a dessiné. L'uniform `fx` est le même, ses rectangles relatifs à la zone et `resolution` donnant sa taille.

```wgsl
// Shades of green, like an old monitor.
fn effect(uv: vec2<f32>) -> vec4<f32> {
    let color = sample_scene(uv);
    let light = dot(color.rgb, vec3<f32>(0.21, 0.72, 0.07));
    return vec4<f32>(0.0, light, 0.0, color.a);
}
```

Comme pour un shader de curseur, `animated = true` le redessine en continu, le fichier est rechargé à l'enregistrement et un shader cassé ne laisse aucun effet.

## Réduction des animations

`reduced_motion = true` coupe toutes les animations, quelle que soit la valeur de
`cursor`. Un effet de fenêtre immobile comme `crt` reste, et votre shader de fenêtre n'est
plus redessiné en continu :

```toml
[effects]
reduced_motion = true
```
