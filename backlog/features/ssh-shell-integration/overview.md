# Blocs et intégration shell via SSH

**Statut** : tâches créées — voir [technical.md](technical.md)

## Contexte

L'intégration shell automatique (zsh, bash, fish) ne vaut que pour le shell lancé par Graphene. Dès qu'on lance `ssh` vers une autre machine, les commandes distantes ne forment plus de blocs : pas de statut, pas de repli, pas de copie de commande ou de sortie, pas de recherche par statut. Kitty (kitten `ssh`), WezTerm (SSH domains) et Warp gardent leur intégration shell sur l'hôte distant.

## Objectif

Retrouver les blocs de commande et l'éditeur de prompt dans une session SSH, sans avoir à installer quoi que ce soit à la main sur le serveur distant.

## Décisions actées

### Déclenchement

- Transparent : l'utilisateur tape `ssh prod` comme d'habitude, depuis un shell intégré par Graphene. Pas de commande dédiée.

### Ce qui est envoyé sur l'hôte distant

Un mode choisi par configuration, global avec des exceptions par couple hôte + utilisateur :

- **cache** (par défaut) : le script d'intégration est copié une fois sur l'hôte distant et réutilisé aux connexions suivantes.
- **sans trace** : le script est envoyé à chaque connexion et ne laisse aucun fichier sur l'hôte.
- **demander** : à la première connexion vers un couple hôte + utilisateur inconnu, une boîte de dialogue propose les autres modes ; le choix est mémorisé dans la configuration par hôte.
- **désactivé** : aucune intégration, session SSH brute (global ou pour un hôte précis).

### Repli

- Shell distant non pris en charge (sh, ash, nushell...) ou injection en échec : un avertissement visible signale que les blocs ne sont pas disponibles sur cet hôte, puis la session continue normalement.

### Périmètre de la première version

- Blocs de commande sur l'hôte distant (statut, repli, copie de commande et de sortie, recherche par statut).
- Éditeur de saisie sur le shell distant.
- Hôte, utilisateur et répertoire courant distants connus de Graphene (titre d'onglet, base des profils automatiques de Layouts).
- Une étiquette discrète `user@hôte` sur les blocs exécutés à distance, pour les distinguer des blocs locaux du même pane.
- SSH imbriqué : un `ssh` lancé depuis l'hôte distant garde aussi l'intégration.
- Shells distants pris en charge : les mêmes qu'en local (zsh, bash, fish).

### Seconde étape

- Mêmes capacités pour `docker exec` / `kubectl exec` et pour `su` / `sudo -i`.

### Hors périmètre

- mosh.

## Ordre des features

- [Layouts et profils](../layouts/overview.md) en dépend : le changement automatique de profil selon l'hôte distant (et l'utilisateur, le répertoire ou la commande dans une session SSH) s'appuie sur la détection faite ici.
- [Intégration tmux -CC](../tmux-control-mode/overview.md) : les blocs dans les panes tmux s'appuieront sur cette feature (hors scope de sa v1).
