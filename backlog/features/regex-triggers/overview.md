# Triggers sur regex

**Statut** : tâches créées — voir [technical.md](technical.md)

## Contexte

iTerm2 applique des triggers à la sortie : une regex qui correspond à une ligne déclenche une action (surligner, notifier, lancer une commande, envoyer du texte, capturer la ligne dans un panneau). C'est puissant, mais la configuration rebute : une liste de regex brutes et d'actions dans une boîte de dialogue, peu de retour sur ce qui correspond.

## Objectif

Proposer des triggers puissants avec une configuration simple :

- des triggers prêts à l'emploi pour les cas courants (erreurs, avertissements, fin de build ou de tests, demande de mot de passe), à activer d'un clic ;
- l'écriture d'un trigger avec un aperçu en direct de ce qu'il attrape dans la sortie réelle ;
- la création d'un trigger depuis une sélection dans une sortie ;
- des actions qui tirent parti des blocs (poser un signet, notifier).

## Décisions actées

- **Configuration simple mais puissante** : l'effort porte autant sur la facilité de configuration que sur les capacités.

### Portée

- Les triggers s'appliquent à la sortie des commandes (les blocs) uniquement : ni le prompt, ni les programmes plein écran.

### Motif

- Texte simple par défaut, avec des interrupteurs regex et casse, comme la recherche d'historique.

### Actions (v1)

- **Surligner** : au choix par trigger, la correspondance seule ou la ligne entière, dans une couleur du thème. Toutes les correspondances sont surlignées.
- **Notifier** : une notification de bureau par bloc, à la première correspondance.
- **Poser un signet** sur le bloc, nommé d'après le trigger. Un signet déjà nommé par l'utilisateur garde son nom.
- Un trigger peut combiner plusieurs actions.
- Envoyer du texte ou lancer une commande : hors v1.

### Application à l'existant

- Un trigger ajouté ou modifié re-surligne l'historique déjà affiché. Notifications et signets ne concernent que la sortie produite ensuite.

### Configuration

- Une section des réglages, qui écrit dans son propre fichier `triggers.toml` ; le fichier reste éditable à la main.
- L'éditeur d'un trigger est dans cette section. Son aperçu en direct liste les lignes des blocs récents du panneau actif qui correspondent, motif surligné, avec leur nombre.
- Un trigger prêt à l'emploi est activé par son identifiant : son motif suit les versions de Graphene. « Personnaliser » le copie en trigger de l'utilisateur.
- Le surlignage teinte le fond ; le texte garde ses couleurs.
- « Créer un trigger » depuis une sélection (clic droit, palette) ouvre l'éditeur avec la sélection comme motif, à ajuster.

### Triggers prêts à l'emploi

- Erreurs et avertissements, fin de build ou de tests, demande de mot de passe.
- Livrés désactivés : proposés dans le panneau, activés d'un clic.

## Hors périmètre

- Envoyer du texte au terminal, lancer une commande externe.
- Signaler un bloc en échec quand son code de sortie est 0.
- Triggers sur les programmes plein écran ou le prompt.
- Rendre cliquables les chemins `fichier:ligne` (voir clickable-file-paths).

## Dépend de

- [Signets sur des blocs](../block-bookmarks/overview.md) : l'action « poser un signet » s'appuie dessus ; à livrer avant, ou l'action arrive dans un second temps.

## Liens

- [Chemins de fichiers cliquables](../clickable-file-paths/overview.md) : détection des chemins, hors de ces triggers.
