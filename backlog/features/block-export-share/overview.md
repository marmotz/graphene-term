# Export et partage d'un bloc

**Statut** : tâches créées — voir [technical.md](technical.md)

## Contexte

Un bloc de commande peut être copié (commande ou sortie) en texte brut. Pour joindre une commande et sa sortie à un ticket, une revue ou une discussion, il faut recomposer le tout à la main, et les couleurs sont perdues. Warp permet de partager un bloc.

## Objectif

Exporter un ou plusieurs blocs (commande, sortie, statut, durée) dans un format prêt à coller ou à joindre : Markdown, HTML avec ses couleurs, texte ANSI ou image PNG.

## Décisions actées

### Contenu

- **Formats** : Markdown, HTML en couleurs, texte ANSI, image PNG.
- **Commande seule** : précédée d'un simple `$`, sans le prompt, qui peut révéler l'utilisateur, la machine et le dossier.
- **Statut et durée** joints à chaque bloc. La durée est mesurée par le shell ; elle est omise quand elle est inconnue. Ni date ni dossier.
- **Couleurs** : HTML et PNG reprennent le thème actif, fond compris.
- **Sortie longue** : les formats texte exportent toute la sortie conservée. Le PNG est refusé au-delà d'une taille maximale, avec un message qui l'explique.

### Blocs concernés

- **Un ou plusieurs blocs**, dans l'ordre du terminal. Sans sélection, le dernier bloc terminé, comme pour les copies actuelles.
- **Sélection multiple** sur les barres de statut : `Maj` + clic étend à une suite de blocs, `Ctrl` + clic ajoute ou retire un bloc.
- **Actions existantes** : copier la commande, copier la sortie et replier portent sur toute la sélection ; les textes copiés sont mis bout à bout.
- **Blocs terminés seulement** : une commande en cours ne s'exporte pas.

### Fenêtre d'export

- **Accès** : une entrée « Exporter le bloc… » du menu contextuel et un raccourci, `Ctrl+Shift+Alt+S` par défaut (`Ctrl+Shift+S` insère un snippet).
- **Contenu** : choix du format, aperçu du résultat, puis Copier ou Enregistrer dans un fichier.
- **Format présélectionné** : le dernier utilisé, Markdown la première fois.
- **Copie HTML** : texte enrichi. Coller dans un mail ou un document donne le rendu en couleurs ; un éditeur de texte reçoit le texte brut.

## Hors périmètre

- Le partage par lien hébergé : l'export reste local, aucune sortie n'est envoyée en ligne.

## Dépend de

- [Aide dans l'application](../in-app-help/overview.md) : seulement sa tâche [#399](https://github.com/marmotz/graphene-term/issues/399), qui partage la base d'interface des réglages. Le reste de l'aide n'est pas nécessaire.

## Liens

- [Signets sur des blocs](../block-bookmarks/overview.md) : exporter les blocs marqués.
