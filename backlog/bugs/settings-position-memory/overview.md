# Les paramètres ne gardent pas la position consultée

**Statut** : terminé, voir [technical.md](technical.md)

## Contexte

Quand on ouvre les paramètres, qu'on retourne sur un terminal puis qu'on revient dans les
paramètres, l'endroit où on se trouvait n'est pas conservé. C'est très gênant à l'usage,
en particulier lors des allers-retours pour vérifier l'effet d'un réglage.

## Objectif

En revenant dans les paramètres, retrouver l'endroit où on était avant de les quitter.

## Décisions actées

- Au retour dans les paramètres, on retrouve la section affichée, la position de
  défilement, les groupes de raccourcis dépliés et le filtre des raccourcis.
- Les dossiers de snippets repliés le restent.
- Le filtre des raccourcis ne reprend le focus que si la page n'était pas défilée.
- Les dialogues et saisies en cours (formulaire de snippet, nom à saisir, raccourci en
  cours de capture, sélecteur de couleur) sont abandonnés, comme aujourd'hui.
- La position est conservée aussi bien en passant sur un terminal qu'en fermant l'onglet
  des paramètres.
- Elle est propre à chaque fenêtre.
- Elle est oubliée à la fermeture de l'application, rien n'est enregistré sur disque.
