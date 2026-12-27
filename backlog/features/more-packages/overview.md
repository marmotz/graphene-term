# Davantage de paquets et de plateformes

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

Publiés aujourd'hui : `.deb`, `.rpm`, AppImage, `.tar.gz` et AUR pour Linux x86-64, `.dmg`
et `.tar.gz` pour macOS. Il manque Linux ARM64, et les `.deb` et `.rpm` se téléchargent à
la main, sans mise à jour par le système. Windows reste hors périmètre
(`docs/dev/vision.md`).

## Objectif

Installer et mettre à jour Graphene avec l'outil habituel de chaque système.

## Décisions actées

- **Linux ARM64** : les mêmes formats qu'en x86-64 (`.deb`, `.rpm`, AppImage, `.tar.gz`,
  AUR).
- **Dépôts apt et dnf signés** : mises à jour par le système.
- **Homebrew** pour macOS, via un tap du projet. L'app reste non notariée (voir
  [project-security](../project-security/overview.md)).
- **Flake Nix**, maintenu dans ce dépôt.
- **Flatpak écarté** : lancer le shell de l'hôte exige une permission qui annule
  l'isolation, et les autres formats couvrent déjà Linux.
- **Hébergement des dépôts** : GitHub Pages ne sert que les index (quelques Ko) ; les
  paquets restent sur les GitHub Releases.
- **openSUSE** : dépôt si le contournement pour zypper fonctionne, sinon `.rpm` à télécharger.
- **Nix** : Linux seulement.
