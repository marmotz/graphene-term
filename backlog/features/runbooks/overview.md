# Runbooks : des blocs rejouables en Markdown

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

Une procédure (installation, incident, mise en production) se recopie à la main du terminal
vers un document, puis du document vers le terminal. L'export Markdown fait déjà la moitié
du chemin.

## Objectif

Transformer une suite de blocs en document que l'on rejoue pas à pas.

## Décisions actées

### Création

- Les blocs sélectionnés s'enregistrent comme runbook : un bloc ```` ```bash ```` par
  commande, sans `$` ni sortie.
- Le texte autour des commandes s'écrit avec son éditeur habituel : pas d'éditeur intégré.

### Ouverture

- N'importe quel fichier `.md` s'ouvre comme runbook : pas de dossier dédié.
- Il s'affiche dans le panneau latéral, à côté du terminal. Un runbook par fenêtre,
  rechargé quand le fichier change.

### Panneau latéral

- Aide, assistant et runbook partagent un seul panneau à onglets, à toute largeur (plus de
  panneaux côte à côte).
- La barre d'onglets apparaît à partir de deux contenus ouverts.
- Ce changement est la première tâche de la feature.

### Rejeu

- Tous les blocs de code s'insèrent au prompt et se copient.
- Les blocs shell (`bash`, `sh`, `zsh`, `fish`, `shell`) ont en plus un bouton
  « Exécuter ».
- Chaque commande demande une action : aucun enchaînement automatique.
- Les commandes partent dans le dernier terminal actif, repéré visuellement. Le broadcast
  s'applique.
- Les paramètres `{{nom}}` utilisent la popup des snippets au premier usage ; la valeur est
  réutilisée dans tout le runbook et reste modifiable.

### État

- Chaque commande lancée affiche son état (en cours, réussie, échouée, durée), aussi quand
  elle est insérée puis lancée à la main sans modification.
- L'état dure le temps de la session ; le fichier n'est jamais modifié par le rejeu.

### Sécurité

- Pas de demande de confiance à l'ouverture.
- Une commande avec des caractères cachés n'est ni insérée ni exécutée, comme pour les
  snippets.
