# Filtrer une sortie sans relancer la commande

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

Pour affiner une longue sortie, on relance la commande suivie de `| grep` ou `| jq`, parfois
plusieurs minutes. La vue structurée filtre et trie déjà JSON, YAML, TOML, CSV et tableaux ;
rien ne permet d'affiner une sortie texte, ni d'enchaîner des filtres.

## Objectif

Affiner la sortie déjà affichée, étape par étape.

## Décisions actées

- Première version centrée sur la sortie texte ; la vue structurée garde son filtre et son tri.
- Des filtres enchaînés : chaque étape est visible, modifiable et retirable.
- Étape texte : texte ou regex, garder ou exclure, avec lignes de contexte avant et après
  (0 par défaut).
- Étape jq : disponible sur une sortie JSON ou JSON Lines, combinable avec les étapes texte.
  Un résultat JSON peut s'ouvrir en vue structurée.
- Fonctionne aussi sur une commande en cours : les étapes texte suivent la sortie ; jq attend
  la fin quand le JSON est incomplet.
- On copie le résultat filtré, ou la commande d'origine suivie des `grep` et `jq` équivalents.
- Les étapes sont conservées tant que le bloc existe ; rien n'est écrit sur disque.
- La sortie d'origine reste intacte.

## Hors périmètre

- Choix des champs et filtres par champ dans la vue structurée.
- Enregistrement de chaînes de filtres réutilisables.
