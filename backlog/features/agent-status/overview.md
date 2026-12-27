# Suivi des agents de code

**Statut** : à concevoir

## Contexte

Avec plusieurs agents de code (Claude Code, Codex...) dans des panneaux différents, il faut
les visiter un par un pour savoir lequel attend une réponse.

## Objectif

Voir d'un coup d'œil l'état de chaque agent et ce qu'il a modifié.

## Propositions (à valider)

- Un état par panneau, repris sur l'onglet : travaille, attend une réponse, terminé.
- Une notification quand un agent attend, et un raccourci vers le prochain qui attend.
- La liste des fichiers modifiés depuis le début de la session de l'agent, à partir de git.
- Un état envoyé par l'agent lui-même (hooks, OSC, `graphene ctl`) plutôt que deviné dans
  son affichage.

## Questions ouvertes

- Quels agents prendre en charge d'abord ?
- Deux agents dans le même dépôt : à qui attribuer un fichier modifié ?
