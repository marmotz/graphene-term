# Gestionnaire d'hôtes SSH

**Statut** : à concevoir

## Contexte

Se connecter à un serveur passe par la commande tapée, un snippet ou un profil écrit à la
main. Les hôtes de `~/.ssh/config` ne sont proposés nulle part.

## Objectif

Retrouver et ouvrir un serveur en quelques touches.

## Propositions (à valider)

- Lister les hôtes de `~/.ssh/config`, fichiers inclus, dans la palette : ouvrir dans un
  onglet ou un panneau.
- Associer un hôte à un profil (couleurs, marquage « production » de
  [risky-command-guards](../risky-command-guards/overview.md)).
- Ouvrir plusieurs hôtes d'un groupe dans un onglet divisé.
- Reconnecter un panneau dont la connexion est tombée.
- Lecture seule : Graphene n'écrit pas dans `~/.ssh/config` et ne stocke aucun mot de
  passe.

## Questions ouvertes

- D'où viennent les groupes : un fichier de Graphene, ou des commentaires de
  `~/.ssh/config` ?
