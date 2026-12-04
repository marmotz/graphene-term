# Restart after a new version is installed

**Statut** : tâches créées — voir [technical.md](technical.md)

## Contexte

Quand une nouvelle version de Graphene est installée alors que le quick terminal est
lancé, l'ancienne version continue de tourner : le quick terminal reste résident
jusqu'à la fin de la session graphique, et il n'existe pas de moyen simple de quitter
Graphene pour repartir sur la nouvelle version.

## Objectif

Détecter qu'une nouvelle version de Graphene a été installée pendant que l'ancienne
tourne, et proposer à l'utilisateur de redémarrer.

## Décisions actées

- « Redémarrer » relance le quick terminal sur le nouveau binaire et fait passer le
  serveur de multiplexage sur ce binaire. La conservation des programmes en cours est à
  vérifier cas par cas dans la conception technique.
- Le redémarrage est proposé par une bannière dans le quick terminal et dans les
  fenêtres ordinaires, avec un bouton « Redémarrer » et un « × » pour reporter, sur le
  modèle de la bannière de mise à jour.
- Le quick terminal peut aussi être quitté en dehors d'une mise à jour : une option
  `graphene --quick-quit` et une action « Quitter le quick terminal » dans
  l'interface (emplacement à fixer dans la conception technique).
- Le redémarrage concerne tout Graphene : chaque fenêtre et le quick terminal reviennent
  sur la nouvelle version avec leurs onglets et leurs programmes.
- Sans serveur de multiplexage, le redémarrage demande confirmation si un programme
  tourne, puis rouvre les onglets dans leurs dossiers.
- Quitter le quick terminal arrête ses programmes, avec le dialogue de fermeture.
- La détection couvre le remplacement de l'exécutable en cours ; une AppImage téléchargée
  sous un autre nom est hors périmètre.
