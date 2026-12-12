[English](../en/profiles-and-layouts.md) · [Español](../es/profiles-and-layouts.md) · [Deutsch](../de/profiles-and-layouts.md) · [Italiano](../it/profiles-and-layouts.md)

# Profils et layouts

Un **profil** est un jeu de réglages nommé pour un panneau : le programme qu'il lance,
son répertoire, son environnement et ses couleurs.

- [Fichiers de profil](#fichiers-de-profil)
- [Clés d'un profil](#clés-dun-profil)
- [Couleurs d'un panneau](#couleurs-dun-panneau)
- [Police d'un panneau](#police-dun-panneau)
- [Profil par défaut](#profil-par-défaut)
- [Sessions enregistrées](#sessions-enregistrées)

## Fichiers de profil

Chaque profil est un fichier du dossier `profiles`, à côté de `config.toml`
(`~/.config/graphene/profiles/` sous Linux). Son nom est celui du fichier sans
`.toml`. Toutes les clés sont facultatives :

```toml
# profiles/prod.toml
command = ["ssh", "prod"]
cwd = "~/work/api"
theme = "gruvbox-dark"

[env]
AWS_PROFILE = "prod"

[font]
family = "JetBrains Mono"
size = 14

[colors]
background = "#3b0000"
```

## Clés d'un profil

| Clé | Effet |
|-----|-------|
| `command` | Programme lancé à la place de votre shell, puis ses arguments. Sans elle, votre shell démarre avec son intégration. |
| `cwd` | Répertoire de départ, `~` pour votre dossier personnel. Sans elle, le répertoire du panneau actif. Un répertoire disparu donne son parent le plus proche. |
| `[env]` | Variables ajoutées à l'environnement du programme. |
| `theme` | Thème du panneau, par son nom : voir [couleurs d'un panneau](#couleurs-dun-panneau). |
| `[font]` | `family`, et `size` : des points de 6 à 72, ou `"+2"` / `"-1"` par rapport à `font.size`. Voir [police d'un panneau](#police-dun-panneau). |
| `[colors]`, `[ui]` | Couleurs remplaçant celles du thème, avec les clés d'un [fichier de thème](themes.md). |

Un fichier est lu clé par clé : une erreur est décrite dans la bannière en haut de la
fenêtre, avec le fichier, la ligne et la clé, et le reste du profil s'applique.
Enregistrer un profil le relit : ses couleurs valent aussitôt pour les panneaux ouverts, sa
commande, son répertoire et ses variables pour les panneaux ouverts ensuite.

## Couleurs d'un panneau

`theme` et `[colors]` / `[ui]` changent la grille et la barre de titre des panneaux du
profil : un fond rouge pour la production, par exemple. La barre d'onglets, la bannière,
les menus, les dialogues et les paramètres gardent le thème de la fenêtre.

- `theme` nomme un thème intégré ou [un thème à vous](themes.md). Sans lui, le profil
  part du thème de la fenêtre.
- `[colors]` et `[ui]` remplacent certaines couleurs de ce thème, les autres restent.
- Un thème inexistant est signalé dans la bannière, et le panneau garde le thème de la
  fenêtre.

Enregistrer le profil, son fichier de thème ou la configuration recolore aussitôt les
panneaux ouverts.

## Police d'un panneau

`[font]` change la police de la grille des panneaux du profil. Les barres de titre et le
reste de l'interface gardent la leur.

- `family` nomme la police de la grille. Sans elle, le panneau utilise `font.family`.
- `size` est un nombre de points, de 6 à 72, ou une chaîne signée comme `"+2"` ou `"-1"`
  ajoutée à `font.size`. Sans elle, le panneau utilise `font.size`.
- Le [zoom du panneau](keybindings.md#défilement-et-taille-de-police) s'ajoute par-dessus, et
  le réinitialiser revient à la taille du profil.
- Les ligatures et `font.features` sont ceux de `config.toml` pour tous les panneaux.

Enregistrer le profil ou la configuration change aussitôt la police des panneaux ouverts.

## Profil par défaut

`profiles.default` nomme le profil des panneaux ouverts sans profil : le premier
panneau, les nouveaux onglets et les divisions. Choisissez-le dans la section
**Profils** de l'[onglet des paramètres](configuration.md#onglet-des-paramètres), ou
dans `config.toml` :

```toml
[profiles]
default = "work"
```

Avec `graphene -e <programme>`, le programme est lancé dans le premier panneau à la
place de la commande du profil, dans le répertoire d'où vous l'avez lancé ; les
variables du profil s'appliquent toujours.

## Sessions enregistrées

Un panneau retient son profil : la [restauration de session](configuration.md#window)
relance sa commande et ses variables, dans le répertoire où était le panneau. Une
fenêtre reprise avec ses programmes les garde tels quels.
