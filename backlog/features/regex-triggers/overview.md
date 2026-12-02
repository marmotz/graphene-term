# Triggers sur regex

**Statut** : en discussion

## Contexte

iTerm2 applique des triggers à la sortie : une regex qui correspond à une ligne déclenche une action (surligner, notifier, lancer une commande, envoyer du texte, capturer la ligne dans un panneau). C'est puissant, mais la configuration rebute : une liste de regex brutes et d'actions dans une boîte de dialogue, peu de retour sur ce qui correspond.

## Objectif

Proposer des triggers puissants avec une configuration simple :

- des triggers prêts à l'emploi pour les cas courants (erreurs, avertissements, fin de build, demande de mot de passe), à activer d'un clic ;
- l'écriture d'un trigger avec un aperçu en direct de ce qu'il attrape dans la sortie réelle ;
- la création d'un trigger depuis une sélection dans une sortie ;
- des actions qui tirent parti des blocs (marquer le bloc, le signaler en échec, notifier).

## Décisions actées

- **Configuration simple mais puissante** : l'effort porte autant sur la facilité de configuration que sur les capacités.

## Liens

- [Signets sur des blocs](../block-bookmarks/overview.md) : marquer un bloc peut être une action de trigger.
