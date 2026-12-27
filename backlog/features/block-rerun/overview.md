# Relancer un bloc

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

Relancer une commande passée demande de la retrouver dans l'historique du shell. La relancer
à chaque modification d'un fichier demande un outil à part (`watch`, `entr`).

## Objectif

Relancer une commande depuis son bloc, une fois ou en continu.

## Décisions actées

La première version contient la relance unique et la relance continue.

### Relance unique

- « Relancer » dans le menu, la palette et les boutons de
  [block-header-details](../block-header-details/overview.md).
- Disponible seulement au prompt. Le texte déjà tapé est conservé et revient après la
  relance.
- Si le dossier courant a changé depuis le bloc : demander entre revenir au dossier
  d'origine, lancer ici ou annuler. Le lancement dans le dossier d'origine est invisible :
  aucun `cd` affiché, et le shell revient ensuite dans le dossier courant.
- Indisponible si le prompt actuel est sur un autre hôte que celui du bloc.

### Relance à chaque changement

- Surveille le dossier du bloc, sans les fichiers exclus par `.gitignore`. La liste se
  modifie au démarrage.
- Une boîte à deux champs au démarrage : dossier surveillé et motifs ignorés en plus de
  `.gitignore`.
- Notification de fin seulement quand le résultat change (succès vers échec, ou l'inverse).
- Un seul bloc, dont la sortie est remplacée à chaque exécution.
- Un changement pendant l'exécution donne une seule relance, après la fin. Une commande
  qui ne se termine pas (serveur) n'est donc pas relancée.
- Indicateur visible avec un bouton d'arrêt. Toute saisie dans le panneau arrête aussi la
  surveillance.
- Locale uniquement : sur un bloc d'une session SSH, elle est indisponible et l'explique.
  La relance unique reste disponible partout.

## Dépend de

- [block-header-details](../block-header-details/overview.md) : la barre d'en-tête qui
  accueillera le bouton « Relancer ».
