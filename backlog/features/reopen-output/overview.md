# Sortie conservée à la réouverture

**Statut** : conception technique, voir [technical.md](technical.md)

## Contexte

La réouverture d'un onglet ou d'un panneau fermé rend des shells neufs, sans la sortie
précédente. Retour d'essai : sans elle, la réouverture perd beaucoup de son intérêt.

## Objectif

Retrouver, dans l'onglet ou le panneau rouvert, ce qu'il affichait à sa fermeture.

## Décisions actées

- La sortie vient de l'[historique de blocs](../block-history/overview.md) sur disque. Elle
  reste donc disponible seulement quand il est activé.
- Tout est réaffiché au-dessus du nouveau shell : les blocs finis, puis la commande en cours
  à la fermeture, suivis d'une ligne de séparation.
- La commande en cours à la fermeture est enregistrée dans l'historique comme
  « interrompue », avec les mêmes masquages et exclusions que les autres.
- Le panneau rouvert montre exactement ce que l'historique contient : les blocs privés,
  exclus ou d'un hôte SSH non admis ne réapparaissent pas, et les secrets restent masqués.
  La mémoire de la fenêtre ne complète pas ces trous.
- Historique désactivé (le défaut) : shell neuf sans sortie, comme aujourd'hui, avec une
  ligne discrète qui dit qu'activer l'historique la conserverait.
- Aucun nouveau réglage : `history.enabled` commande la fonction.
- Les blocs réaffichés sont de vrais blocs (copie, repli, export, relance).
- La commande en cours n'est enregistrée que pour les fermetures rouvrables, pas à la
  fermeture de la fenêtre ni du dernier panneau.

## Dépend de

[block-history](../block-history/overview.md).

## Hors périmètre

- La session restaurée au lancement et le redémarrage.
- La pile des fermetures elle-même : inchangée, oubliée à la fermeture de la fenêtre.
