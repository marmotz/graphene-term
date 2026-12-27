# Reconnaître et grouper ses onglets

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

Avec beaucoup d'onglets, seul le titre les distingue, et il se tronque vite.

## Objectif

Retrouver un onglet sans lire tous les titres.

## Décisions actées

Périmètre : icônes, couleurs et groupes, dans la même feature, livrés d'un bloc.

### Icônes

- Automatique selon le programme du volet actif (shell, éditeur, `ssh`, `docker`...),
  dessinée avec la police d'icônes embarquée.
- L'automatique est désactivable.
- On peut fixer une icône à la main pour un onglet.

### Couleurs

- Choisie depuis le menu de l'onglet ou la palette de commandes.
- Le profil donne la couleur par défaut ; le choix manuel l'emporte.
- La couleur suit le volet actif ; les règles de bascule automatique la changent aussi.
- Palette de couleurs nommées qui suivent le thème, plus une couleur libre en
  hexadécimal.

### Groupes

- Nommés, colorés et repliables.
- Créés depuis le menu de l'onglet ou la palette ; on glisse un onglet dans un groupe
  ou hors de lui.
- Glisser l'étiquette déplace le groupe entier ; un clic le replie ou le déplie.
- Replié : une étiquette avec le nom et le nombre d'onglets, et un signal si un onglet
  caché a une activité ou une erreur. Aller à un onglet caché déplie le groupe.
- La couleur du groupe marque son étiquette et un liseré ; chaque onglet garde la sienne.

### Persistance

- Icônes choisies, couleurs et groupes sont gardés dans la session et les layouts.
