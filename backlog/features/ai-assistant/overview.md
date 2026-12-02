# Assistant IA optionnel

**Statut** : en discussion

## Contexte

Warp et Wave intègrent une IA qui lit les sorties du terminal : expliquer une erreur, proposer une commande, corriger une commande ratée. Une partie des utilisateurs se méfie d'une IA imposée ou qui envoie leur terminal dans le cloud. Les blocs de commande de Graphene donnent un contexte précis (commande, sortie, statut, répertoire) à transmettre.

## Objectif

Proposer un assistant IA entièrement optionnel, désactivé par défaut, qui travaille sur un bloc ou une sélection : expliquer une erreur, proposer ou corriger une commande. L'utilisateur choisit le modèle et voit ce qui est envoyé.

## Décisions actées

- **Optionnel** : l'assistant est désactivé par défaut.
- **Fournisseur au choix** : un modèle local, ou un fournisseur externe (Claude, Codex, etc.).
