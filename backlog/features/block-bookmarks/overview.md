# Signets sur des blocs

**Statut** : terminé — voir [technical.md](technical.md)

## Contexte

Dans un long historique, retrouver un bloc précis (le build qui passait, la sortie à garder) demande de faire défiler ou de chercher. Rien ne permet de marquer un bloc, et les plus anciens disparaissent quand le scrollback est plein.

## Objectif

Marquer un bloc d'un signet, aller d'un bloc marqué à l'autre, et garder les blocs marqués à l'abri de la purge du scrollback.

## Décisions actées

### Marquer

- Un bloc se marque, ou perd son signet, par une icône à côté du chevron de sa carte (visible au survol, permanente si le bloc est marqué), par `Ctrl+Shift+M`, par le menu du clic droit et par la palette de commandes.
- L'icône a sa place réservée dans la marge droite, élargie pour tous les panneaux : elle ne cache jamais de texte, au prix d'une à deux colonnes.
- Sans bloc sélectionné, le raccourci agit sur le dernier bloc terminé, comme copier et replier. La commande en cours se marque par son icône, ou une fois sélectionnée.
- Le bloc dont la commande tourne encore peut être marqué ; le signet reste une fois la commande terminée. À l'invite vide, il n'y a rien à marquer.

### Nommer

- Un signet peut porter un nom, facultatif. Marquer reste instantané, sans saisie.
- L'action « Nommer le signet » (clic droit, palette, double-clic sur le nom) ouvre une boîte centrée, la même que pour renommer un onglet. Sur un bloc non marqué, elle le marque aussi.
- Le nom s'affiche en haut à droite de la carte, à côté de l'icône, tronqué si la place manque, y compris quand le bloc est replié.
- Retirer un signet efface aussi son nom.

### Naviguer

- `Ctrl+Alt+PageUp` / `Ctrl+Alt+PageDown` sélectionne le bloc marqué précédent / suivant du panneau.
- Au dernier bloc marqué dans un sens, le raccourci ne fait plus rien, comme pour la navigation entre blocs.
- Les raccourcis sont modifiables, comme les autres.

### Lister

- `Ctrl+Alt+B` ou la palette de commandes ouvre la liste des blocs marqués du panneau, le plus récent en premier : nom, sinon commande, avec le statut.
- La saisie filtre sur le nom et la commande ; `Entrée` sélectionne le bloc et fait défiler jusqu'à lui.
- Sans bloc marqué, l'action n'est pas proposée et le raccourci ne fait rien.

### Protéger de la purge

- Les blocs marqués ne comptent pas dans l'historique : ils ont leur propre plafond, égal à `scrollback.lines`. Une grosse sortie ne peut donc pas effacer les signets. La mémoire est au pire doublée.
- Au-delà de ce plafond, le plus ancien bloc marqué est purgé : la protection n'est pas absolue.
- Un bloc marqué reste à sa place dans l'historique, dans l'ordre chronologique. Les blocs purgés autour de lui disparaissent sans repère.

### Conserver

- Les signets, leurs noms et leurs blocs reviennent quand une fenêtre est reprise (plantage, fermeture en gardant les programmes, mise à jour de Graphene), comme les blocs repliés. Ils disparaissent avec leur panneau.

## Hors périmètre

- Liste des signets de tous les panneaux, filtre « Marqués » dans la barre de recherche.

## Liens

- [Export et partage d'un bloc](../block-export-share/overview.md) : exporter les blocs marqués.
- [Triggers sur regex](../regex-triggers/overview.md) : un trigger peut marquer un bloc.

## Ordre des features

- [Triggers sur regex](../regex-triggers/overview.md) dépend de cette feature : son action « poser un signet » la suppose livrée.
