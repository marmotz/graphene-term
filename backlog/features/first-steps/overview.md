# Premiers pas et aide aux débutants

**Statut** : terminé, voir [technical.md](technical.md)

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
- Étapes : thème, police et taille, astuces et assistant IA (facultatif, formulaire du
  fournisseur intégré), raccourcis clés avec le lien vers l'aide. On peut le passer.
- Enregistrer un fournisseur active l'assistant, sans interrupteur dans la fenêtre.
- Aucun réglage ne désactive la fenêtre.
- Affiché tant qu'il n'a jamais été vu, y compris aux utilisateurs existants après la mise
  à jour. Relançable depuis la palette de commandes.

### Explications d'erreurs

- Sous un bloc en échec, une explication locale, sans IA : commande introuvable, droits
  refusés, fichier absent, port occupé, disque plein.
- Une ou deux phrases et une commande suggérée, avec un bouton pour l'insérer dans la
  saisie et un autre pour l'exécuter.
  Pour une commande introuvable : une recherche de paquet.
- Affichée sous la dernière commande en échec seulement.
- Reconnaissance par le code de sortie (126, 127), complétée par le texte des messages en
  anglais, français, espagnol, allemand et italien.
- Désactivables avec les astuces (`help.tips`).

## Limites

- Les explications dépendent de l'intégration shell : sans elle, il n'y a pas de bloc.
