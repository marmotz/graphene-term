# Mode présentation

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

Montrer son terminal en vidéo ou en partage d'écran demande de tout préparer : agrandir le
texte, couper les notifications, cacher les secrets.

## Objectif

Présenter son terminal sans préparation.

## Décisions actées

- Le mode s'active par la palette ou par un raccourci configurable, et ne concerne que la
  fenêtre courante. En le quittant, tout revient à l'état précédent.
- Quatre effets, chacun désactivable dans les réglages :
  - texte des panneaux agrandi, en pourcentage réglable ;
  - touches affichées à l'écran ;
  - notifications coupées ;
  - secrets reconnus masqués.
- Touches affichées : uniquement les raccourcis et les touches spéciales, jamais le texte
  tapé. Un mot de passe ne peut donc pas apparaître.
- Masquage : tout l'affichage du panneau (historique, sortie en cours, ligne de saisie).
  Les secrets sont remplacés par des puces, aussi dans les titres et la palette.
  L'identité (utilisateur, machine, dossier personnel) n'est pas masquée.
- Un toast bref signale l'activation du mode, sans indicateur permanent.
- La détection ne trouve pas tous les secrets : le toast d'activation et une mention sous la
  case de masquage des réglages le disent.
- L'enregistrement d'une session est traité à part :
  [session-recording](../session-recording/overview.md).

## Dépend de

- [ui-consistency](../ui-consistency/overview.md),
  [#703](https://github.com/marmotz/graphene-term/issues/703) : toasts dessinés en egui, puis
  [#712](https://github.com/marmotz/graphene-term/issues/712) : toasts empilés, avec niveaux.
- [redacted-export](../redacted-export/overview.md),
  [#658](https://github.com/marmotz/graphene-term/issues/658) : détection des secrets
  partagée.

## Ordre des features

- [session-recording](../session-recording/overview.md) dépend de cette feature.
