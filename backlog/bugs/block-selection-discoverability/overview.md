# La sélection de plusieurs blocs est introuvable

**Statut** : tâches créées — voir [technical.md](technical.md)

## Contexte

L'export de plusieurs blocs demande de les sélectionner d'abord, mais cette sélection ne se
découvre pas :

- elle se fait uniquement par `Shift` + clic ou `Ctrl` + clic (`Cmd` sur macOS) sur la barre
  d'état fine, dans la marge gauche du bloc ;
- `Shift` + clic sur le texte du bloc ne sélectionne aucun bloc ;
- ni le menu du clic droit ni le menu ajouté récemment ne proposent d'option pour
  sélectionner des blocs.

Constaté à l'usage : un utilisateur qui connaît l'existence de l'export de plusieurs blocs
n'a pas réussi à les sélectionner.

## Objectif

La sélection de plusieurs blocs doit être visible et compréhensible sans lire la
documentation. La fonctionnalité est à revoir.

## Décisions actées

- Menu du clic droit : « Sélectionner le bloc », « Sélectionner jusqu'ici »,
  « Tout désélectionner ».
- Palette de commandes : « Sélectionner tous les blocs » et « Tout désélectionner ».
- En-tête désactivé : la case s'affiche quand même dès qu'un bloc est sélectionné, sans
  boutons ni menu.
- La barre de sélection est flottante, en bas du panneau.
- Une case à cocher apparaît sur l'en-tête d'un bloc au survol.
- La barre d'état devient plus visible : zone cliquable élargie, surbrillance au survol,
  infobulle.
- Un clic simple sur l'en-tête sélectionne ce bloc seul. `Shift` + clic et `Ctrl` + clic
  (`Cmd` sur macOS) sélectionnent sur l'en-tête comme sur la barre d'état.
- Sur le texte d'un bloc, `Shift` + clic continue d'étendre la sélection de texte.
- Dès qu'un bloc est sélectionné, les cases restent visibles sur tous les blocs, avec
  « N blocs sélectionnés » et les actions Copier, Exporter, Annuler.
- La fenêtre d'export ne permet pas de choisir les blocs : la sélection se fait avant,
  dans le terminal.
