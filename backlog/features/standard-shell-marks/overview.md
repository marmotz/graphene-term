# Blocs avec les marques standard OSC 133 et OSC 7

**Statut** : tâches créées — voir [technical.md](technical.md)

## Contexte

Les blocs demandent l'intégration de Graphene (zsh, bash, fish). Avec nushell,
`docker exec`, `sudo -i` ou un shell lancé à la main, il n'y a ni blocs ni dossier courant.
Beaucoup de shells savent pourtant émettre OSC 133 (début et fin d'une commande) et OSC 7
(dossier).

`docs/dev/decisions.md` (« One terminal per block ») écarte ces marques volontairement :
les thèmes de prompt les réécrivent, ce qui cassait les blocs.

## Objectif

Avoir des blocs, même réduits, là où l'intégration ne s'installe pas.

## Décisions actées

- Périmètre (revu le 2027-01-02) : l'intégration complète s'installe automatiquement,
  sans rien configurer, dans les shells ouverts par `sudo`, `su`, `docker` / `podman`
  (`exec`, `run`, `compose exec`) et dans un shell tapé à la main. La lecture des marques
  standard reste le repli là où elle ne s'installe pas.
- Les marques ne sont lues que là où l'intégration n'est pas active : shell principal sans
  intégration, ou pendant une commande en cours d'un shell intégré (`sudo -i`,
  `docker exec`, shell lancé à la main), où le shell interne découpe aussi des blocs.
- Les marques ne sont pas authentifiées : un bloc réduit a le découpage (pliage, copie,
  marque-page), le statut et la durée. Pas d'éditeur de saisie riche, pas d'historique,
  pas de relance automatique de commande.
- Seuls le début et la fin de commande sont lus, jamais le prompt (réponse au problème
  d'origine avec powerlevel10k et les thèmes proches).
- Actif par défaut, désactivable par un réglage.
- Le dossier reçu par OSC 7 n'est pris en compte que s'il nomme cette machine.
- Documenter la configuration de nushell et des shells dans un conteneur.
