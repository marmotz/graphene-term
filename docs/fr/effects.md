[English](../en/effects.md) · [Español](../es/effects.md) · [Deutsch](../de/effects.md) · [Italiano](../it/effects.md)

# Effets visuels

Graphene peut animer le curseur de texte. Les effets sont désactivés par défaut : le
terminal dessine alors exactement comme sans eux et ne se réveille jamais pour eux.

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

L'effet n'est dessiné que dans le panneau actif, par-dessus son texte et sous les
dialogues. Il s'arrête quand la fenêtre n'a pas le focus.

## Réduction des animations

`reduced_motion = true` coupe toutes les animations, quelle que soit la valeur de
`cursor` :

```toml
[effects]
reduced_motion = true
```
