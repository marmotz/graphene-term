# Amélioration des snippets : création dans le répertoire courant

**Statut** : tâches créées — voir [technical.md](technical.md)

## Contexte

Il n'est pas facile de créer un snippet dans le répertoire courant. Dans la section
Snippets des réglages, rien n'indique que c'est possible : le bouton de création de
`.graphene/snippets/` n'apparaît qu'après un clic sur « Ajouter un emplacement »
(`src/settings/view/snippets.rs`, bloc `if self.adding`). L'utilisateur ne l'a pas trouvé.

## Objectif

Pouvoir facilement créer des snippets dans le répertoire courant.

## Décisions actées

- Traité comme un bug.
- Le répertoire courant du volet actif est proposé directement dans le sélecteur
  d'emplacement de la section Snippets ; `.graphene/snippets/` est créé au premier snippet.
- L'entrée affiche le chemin et suit le dossier du volet actif, réglages ouverts. Une
  saisie en cours reste sur son dossier d'origine.
- Un sous-dossier d'un projet est aussi proposé comme dossier courant.
- À l'ouverture, « Snippets globaux » reste sélectionné.
- « Mes snippets » est renommé « Snippets globaux » (« Global snippets » en anglais).
- Hors périmètre : création depuis la palette ou depuis une commande.
