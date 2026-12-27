# Gestionnaire d'hôtes SSH

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

Se connecter à un serveur passe par la commande tapée, un snippet ou un profil écrit à la
main. Les hôtes de `~/.ssh/config` ne sont proposés nulle part.

## Objectif

Retrouver et ouvrir un serveur en quelques touches.

## Décisions actées

Tout ce qui suit fait partie de la première version.

### Liste et ouverture

- La palette de commandes liste les hôtes nommés de `~/.ssh/config`, fichiers inclus. Les
  motifs contenant `*` ou `?` sont ignorés.
- La palette accepte aussi un hôte saisi librement, précédé de `ssh ` (ex.
  `ssh user@serveur`).
- Tous les hôtes nommés sont listés : pas de liste d'exclusion.
- L'ouverture est au choix : nouvel onglet ou panneau divisé.
- La connexion passe par un nouveau shell qui lance `ssh hôte` : l'intégration SSH est
  active et le panneau reste ouvert après la déconnexion.

### Apparence par hôte

- Pas de nouveau mécanisme : les règles `[[profiles.rules]]` existantes (`host ~ "prod*"`)
  s'appliquent, sur l'alias comme sur le `HostName`. La feature vérifie qu'elles fonctionnent pour les hôtes ouverts depuis la
  palette et le documente.

### Reconnexion

- Après une coupure, Graphene propose de reconnecter par une action explicite. Pas de
  nouvelle tentative automatique.
- Cela vaut pour tout `ssh` d'un shell intégré, ouvert depuis la palette ou tapé à la main.

### Limites

- Lecture seule : Graphene n'écrit pas dans `~/.ssh/config` et ne stocke aucun mot de
  passe.
- Pas de groupes d'hôtes : les layouts couvrent l'ouverture de plusieurs connexions dans
  un onglet divisé.
