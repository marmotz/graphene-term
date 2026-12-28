# Premiers pas et aide aux débutants

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

- Au premier lancement, l'aide s'ouvre sur la page d'accueil et prend plus de 40 % de la
  fenêtre : beaucoup à lire avant de commencer.
- Un message comme `command not found` ou `Permission denied` n'aide pas un débutant.
  L'assistant peut l'expliquer, mais il est facultatif et demande un fournisseur.

## Objectif

Un premier lancement accueillant, et des erreurs courantes compréhensibles sans IA.

## Décisions actées

Deux volets dans la même feature, réalisables indépendamment.

### Assistant de démarrage

- Il remplace l'ouverture automatique de la page d'accueil, et renvoie vers elle par un lien.
- Étapes : thème, police et taille, raccourcis clés, assistant IA (facultatif, formulaire
  du fournisseur intégré). On peut le passer.
- Affiché tant qu'il n'a jamais été vu, y compris aux utilisateurs existants après la mise
  à jour. Relançable depuis la palette de commandes.

### Explications d'erreurs

- Sous un bloc en échec, une explication locale, sans IA : commande introuvable, droits
  refusés, fichier absent, port occupé, disque plein.
- Une ou deux phrases et une commande suggérée, insérée dans la saisie sans être exécutée.
  Pour une commande introuvable : une recherche de paquet.
- Affichée sous la dernière commande en échec seulement.
- Reconnaissance par le code de sortie (126, 127), complétée par le texte des messages en
  anglais, français, espagnol, allemand et italien.
- Désactivables avec les astuces (`help.tips`).

## Limites

- Les explications dépendent de l'intégration shell : sans elle, il n'y a pas de bloc.
