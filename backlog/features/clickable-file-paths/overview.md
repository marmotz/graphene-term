# Chemins de fichiers cliquables

**Statut** : tâches créées — voir [technical.md](technical.md)

## Contexte

Les sorties de compilateurs, de linters, de tests et de `grep -n` affichent des chemins sous la forme `fichier:ligne` ou `fichier:ligne:colonne`. Graphene rend cliquables les liens OSC 8 et les URL détectées, mais pas ces chemins. iTerm2 (semantic history) et Kitty (hints) les ouvrent dans l'éditeur, à la bonne ligne.

## Objectif

Ouvrir un chemin de fichier affiché dans une sortie, à la bonne ligne quand elle est donnée, d'un clic, dans l'éditeur de l'utilisateur (`$EDITOR`, ou une règle par extension). Les chemins relatifs sont résolus depuis le répertoire de la commande qui les a affichés.

## Décisions actées

### Détection

- Est cliquable tout chemin d'un **fichier existant**, avec ou sans `:ligne` ou `:ligne:colonne`. Les dossiers affichés en texte ne le sont pas.
- Un chemin relatif est résolu depuis le répertoire de la commande qui l'a affiché : celui du début de la commande, puis celui de la fin (`cd x && ...`).
- Un chemin avec espaces est reconnu s'il est entre guillemets ou si ses espaces sont échappés par `\`. Sinon, un espace termine le chemin.
- Dans une session SSH, aucun chemin n'est détecté, pour ne jamais ouvrir un fichier local homonyme.

### Geste

- Le même que pour les URL : clic simple, ou `Ctrl`+clic là où un programme capte la souris.

### Choix de l'application

Dans cet ordre :

1. la règle de l'utilisateur pour l'extension du fichier ;
2. pour un fichier non textuel (image, PDF, archive) : l'application par défaut du bureau ;
3. pour un fichier texte : `$VISUAL` ou `$EDITOR` ;
4. si aucun des deux n'est défini : l'application par défaut du bureau, sans aller à la ligne.

Les liens `file:` existants (OSC 8 et URL détectées) suivent les mêmes règles pour les fichiers. Leurs dossiers s'ouvrent toujours dans le gestionnaire de fichiers.

### Où s'ouvre l'éditeur

- Les éditeurs graphiques courants sont reconnus et lancés sans panneau. Tout autre éditeur s'ouvre dans un panneau divisé.
- La division suit la plus grande dimension du panneau courant : plus large que haut, le nouveau panneau va à droite ; plus haut que large, il va en dessous.
- Si le panneau est trop petit, Graphene essaie l'autre sens, puis ouvre un nouvel onglet.
- Fermer un panneau d'éditeur demande confirmation, comme pour tout programme en cours.
- Une règle par extension peut préciser le mode, panneau ou externe.

### Réglages

- Un interrupteur active ou désactive les chemins cliquables. Il est activé par défaut et placé au-dessus des règles.
- Les règles par extension (extensions, commande, mode) se modifient dans un tableau de la fenêtre des réglages et sont enregistrées dans le fichier de configuration.

## Hors périmètre

- L'ouverture de fichiers distants dans une session SSH.

## Liens

- [Hints / quick select](../hints-quick-select/overview.md) : en dépend ; les hints reprennent la détection et l'ouverture des chemins de cette feature, qui passe donc avant.
- [Intégration shell via SSH](../ssh-shell-integration/overview.md) : préalable possible à une future ouverture des fichiers distants.
- [Assistant IA](../ai-assistant/overview.md) : en dépend par la tâche [#341](https://github.com/marmotz/graphene-term/issues/341) (répertoire de chaque commande) de cette feature.
