# Importer des thèmes d'autres terminaux

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

Graphene a huit thèmes intégrés, ce qui est peu face aux centaines de Ghostty ou de Kitty.
Venir d'un autre terminal oblige à recopier ses couleurs à la main.

## Objectif

Garder son thème en passant à Graphene, et avoir plus de choix dès l'installation.

## Décisions actées

- Formats importés : iTerm2, Kitty, Alacritty et Ghostty.
- Accès : depuis l'éditeur de thèmes et en ligne de commande.
- Seules les couleurs sont importées : ni la police, ni les raccourcis.
- Les couleurs propres à Graphene (blocs, interface, recherche) sont déduites des couleurs
  importées, puis ajustables dans l'éditeur.
- Depuis l'éditeur, le thème importé s'ouvre en aperçu : il n'est conservé qu'après
  enregistrement.
- Si le nom existe déjà, l'import demande s'il faut remplacer ou renommer. En ligne de
  commande, il refuse sans option explicite.
- La feature ajoute une dizaine de thèmes intégrés très demandés, après vérification de la
  licence de chacun.

- Pendant l'aperçu, le terminal prend les couleurs importées. « Enregistrer » ajoute le
  thème à la liste sans l'activer.
- Le remplacement ne vaut que pour un thème de l'utilisateur : si le nom est celui d'un
  thème intégré, il faut renommer.
- Thèmes intégrés ajoutés : Dracula, Nord, Tokyo Night, One Dark, Rosé Pine, Rosé Pine
  Dawn, Everforest Dark, Kanagawa, Ayu Dark, Nightfox.
