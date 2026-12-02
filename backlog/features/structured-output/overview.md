# Vue structurée d'une sortie

**Statut** : en discussion

## Contexte

Beaucoup de commandes produisent des données structurées : JSON (`curl`, `kubectl -o json`, `jq`), CSV, ou tableaux alignés (`ps`, `docker ps`, `kubectl get`). Dans un terminal, on les lit en texte brut. Wave prévisualise des fichiers JSON ou CSV, mais pas la sortie d'une commande.

## Objectif

Sur un bloc dont la sortie est structurée, une bascule affiche une vue adaptée : un tableau triable et filtrable pour du CSV ou un tableau aligné, un arbre repliable pour du JSON. Revenir au texte brut reste toujours possible.

## Décisions actées

<À remplir au fil de la discussion.>
