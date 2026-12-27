# Runbooks : des blocs rejouables en Markdown

**Statut** : à concevoir

## Contexte

Une procédure (installation, incident, mise en production) se recopie à la main du terminal
vers un document, puis du document vers le terminal. L'export Markdown fait déjà la moitié
du chemin.

## Objectif

Transformer une suite de blocs en document que l'on rejoue pas à pas.

## Propositions (à valider)

- Enregistrer les blocs sélectionnés dans un fichier Markdown du projet, texte libre autour
  des commandes.
- Ouvrir ce fichier dans un panneau : chaque commande s'insère au prompt d'un clic, son
  état s'affiche à côté.
- Des paramètres `{{nom}}`, comme dans les snippets.
- Rien ne s'exécute sans une action pour chaque commande.

## Questions ouvertes

- Réutiliser le moteur Markdown de l'aide ?
- Un fichier de projet vient peut-être d'un inconnu : quelle confiance lui accorder ?
