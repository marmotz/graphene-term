# Aide et documentation dans l'application

**Statut** : tâches créées — voir [technical.md](technical.md)

## Contexte

Le guide utilisateur est complet, mais il vit dans `docs/` et sur GitHub, hors de l'application. Dans Graphene, la fenêtre de réglages ne porte que de courtes explications par endroits, et rien n'explique les fonctions de l'app (blocs, panes, broadcast, recherche) à qui ne lit pas la doc. Beaucoup de fonctions restent ainsi invisibles.

## Objectif

Améliorer fortement l'aide dans l'application :

- **Réglages** : chaque réglage explique ce qu'il fait, sa valeur par défaut et son effet, au plus près du contrôle, et renvoie à la page de doc qui le détaille.
- **Application** : accéder à l'aide depuis l'app (raccourcis, fonctions, guide), dans la langue de l'interface, sans quitter Graphene.

## Décisions actées

- **Amélioration drastique** : l'objectif n'est pas quelques infobulles, mais une aide qui couvre les réglages et l'application en général.
- **Panneau d'aide intégré** : un panneau sur la droite de la fenêtre (terminal rapide compris) affiche le guide, hors ligne, avec navigation entre les pages et recherche. Il réduit la zone des panes, sa largeur se règle à la souris et est mémorisée, et il peut s'afficher à côté de l'onglet réglages. Un lien vers la doc en ligne reste proposé.
- **Une seule source** : la fenêtre d'aide affiche les pages du guide `docs/`, embarquées dans l'application. Pas de textes d'aide rédigés à part.
- **Guide en 5 langues** : le guide est traduit en espagnol, allemand et italien (`docs/es/`, `docs/de/`, `docs/it/`), comme l'interface. La fenêtre d'aide suit la langue de l'interface.
- **Synchro de la doc en 5 langues** : la règle de `AGENTS.md` (anglais et français à jour dans le même changement) s'étend aux 5 langues du guide.
- **Réglages** : sous chaque contrôle, une ligne courte et discrète, toujours visible (effet, valeur par défaut), traduite comme l'interface, et un lien « En savoir plus » qui ouvre la section du guide dans la fenêtre d'aide.
- **Aide-mémoire des raccourcis** : une vue liste les raccourcis actifs, remappages compris. Elle s'ouvre par un raccourci et depuis la palette de commandes. Elle range les raccourcis dans les mêmes groupes que la section Raccourcis des réglages, avec le même comportement : groupes repliés à l'ouverture, nombre de raccourcis sur l'en-tête, groupes dépliés par le filtre, « tout déplier » et « tout replier ».
- **Aide dans la palette** : chaque action de la palette porte une courte description et peut ouvrir sa page d'aide.
- **Accueil au premier lancement** : un écran présente les fonctions clés. Les nouveaux utilisateurs le voient au premier lancement, les utilisateurs existants une fois après la mise à jour qui l'introduit. Il se rejoue depuis l'aide ou la palette.
- **Astuces contextuelles** : une indication ponctuelle apparaît quand une fonction devient utile (ex. premier split, première commande longue). Chaque astuce ne s'affiche qu'une fois, dans une bulle qui reste jusqu'à ce que l'utilisateur la ferme. Six astuces au départ : pas encore de split après 5 minutes, deuxième pane, commande longue, troisième onglet, long défilement vers le haut, dix raccourcis sans palette.
- **Réglage des astuces** : un réglage, activé par défaut, coupe les astuces contextuelles et l'accueil.
- **Livraison par blocs** : une seule feature, découpée en tâches livrables séparément (fenêtre d'aide, traduction du guide, réglages, aide-mémoire des raccourcis, palette, accueil, astuces).

## Ordre des features

- [`whats-new`](../whats-new/overview.md) dépend de cette feature : il affiche les
  nouveautés de chaque version dans la fenêtre d'aide, et attend donc sa livraison.
- [`block-export-share`](../block-export-share/overview.md) et [`ai-assistant`](../ai-assistant/overview.md) dépendent de la tâche [#399](https://github.com/marmotz/graphene-term/issues/399) de cette feature (couche egui partagée). `ai-assistant` ouvre aussi un panneau à droite : la cohabitation des deux panneaux sera décidée quand l'assistant sera repris.
- [`shortcut-groups`](../shortcut-groups/overview.md) : l'aide-mémoire des raccourcis
  reprend les groupes de la section Raccourcis des réglages. La première des deux
  features livrée définit la liste des groupes, l'autre la reprend.
