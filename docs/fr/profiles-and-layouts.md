[English](../en/profiles-and-layouts.md) · [Español](../es/profiles-and-layouts.md) · [Deutsch](../de/profiles-and-layouts.md) · [Italiano](../it/profiles-and-layouts.md)

# Profils et layouts

Un **profil** est un jeu de réglages nommé pour un panneau : le programme qu'il lance,
son répertoire et son environnement.

- [Fichiers de profil](#fichiers-de-profil)
- [Clés d'un profil](#clés-dun-profil)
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
| `theme` | Nom d'un thème. Vérifié, pas encore appliqué. |
| `[font]` | `family`, et `size` : des points de 6 à 72, ou `"+2"` / `"-1"` par rapport à `font.size`. Vérifié, pas encore appliqué. |
| `[colors]`, `[ui]` | Couleurs remplaçant celles du thème, avec les clés d'un [fichier de thème](themes.md). Vérifié, pas encore appliqué. |

Un fichier est lu clé par clé : une erreur est décrite dans la bannière en haut de la
fenêtre, avec le fichier, la ligne et la clé, et le reste du profil s'applique.
Enregistrer un profil le relit : il vaut pour les panneaux ouverts ensuite.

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
