# Vue structurée d'une sortie

**Statut** : tâches créées — voir [technical.md](technical.md)

## Contexte

Beaucoup de commandes produisent des données structurées : JSON (`curl`, `kubectl -o json`, `jq`), YAML, TOML, CSV, ou tableaux alignés (`ps`, `docker ps`, `kubectl get`). Dans un terminal, on les lit en texte brut. Wave prévisualise des fichiers JSON ou CSV, mais pas la sortie d'une commande.

## Objectif

Sur un bloc dont la sortie est structurée, une bascule affiche une vue adaptée : un tableau triable et filtrable pour du CSV ou un tableau aligné, un arbre repliable pour du JSON, du YAML ou du TOML. Revenir au texte brut reste toujours possible.

## Décisions actées

### Formats

- **Tableaux** : CSV / TSV, et tableaux alignés en colonnes (`ps`, `docker ps`, `kubectl get`).
- **Arbres** : JSON (y compris JSON Lines), YAML, TOML.

### Déclenchement et affichage

- **Détection + bouton** : Graphene reconnaît le format de la sortie et affiche une bascule discrète sur le bloc. Rien ne change sans action de l'utilisateur.
- **Pas de forçage** : seuls les formats détectés sont proposés ; on ne peut pas imposer un format à une sortie non reconnue.
- **Dans le bloc** : la vue remplace la sortie sur place ; la même bascule revient au texte brut.
- **Pas de mémoire** : chaque bloc s'ouvre en texte, la bascule est ponctuelle (ni par commande, ni globale).
- **Accès** : une étiquette cliquable (`JSON`, `CSV`, `Tableau`...) sur la ligne de commande du bloc, une entrée du menu contextuel, et `Ctrl+Shift+J`.
- **Rendu** : la vue est dessinée en texte dans la grille du terminal, comme une sortie : repli, défilement, sélection et recherche restent ceux des blocs.

### Commande en cours

- **Formats ligne à ligne en direct** : CSV / TSV, tableau aligné et JSON Lines sont proposés et mis à jour pendant que la commande tourne.
- **Documents complets à la fin** : JSON, YAML et TOML ne sont proposés qu'une fois la commande terminée, un document partiel ne pouvant pas s'analyser.

### Grosses sorties

- Au-delà de 1 Mio, la bascule reste proposée mais avec un avertissement de lenteur ; l'utilisateur décide. Taille fixe, non configurable.

### Actions dans la vue

- **À la souris** : clic pour déplier, trier ou filtrer ; copies et export au clic droit. Le clavier reste au terminal, sauf dans la ligne de filtre en tête de la vue.
- **Tableau** : trier par colonne, filtrer les lignes.
- **Arbre** : replier / déplier, rechercher un nœud par clé ou valeur.
- **Copier** : une valeur, une ligne, un sous-arbre, ou tout le contenu. Une ligne de tableau est copiée telle qu'elle était dans la sortie.
- **Copier le chemin** d'un nœud de l'arbre (ex. `.items[0].name`), réutilisable avec `jq`.
- **Exporter** : convertir la vue en CSV, JSON, YAML, TOML ou Markdown, vers le presse-papiers. Seules les conversions qui ont un sens pour la vue sont proposées (un arbre profond ne devient pas un CSV).
- **Affiché ou tout** : quand un tri ou un filtre est actif, « Copier tout » et « Exporter » proposent les deux : ce qui est affiché, ou toutes les données dans l'ordre d'origine.

## Hors périmètre

- Forcer un format non détecté.
- Enregistrer l'export dans un fichier : l'export vers fichier d'un bloc relève de [block-export-share](../block-export-share/overview.md).
- Modifier les données dans la vue : elle reste en lecture.
