# Clés de configuration inconnues

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

Une clé inconnue de `config.toml` est ignorée, mais elle est signalée comme une erreur : bandeau rouge, sans bouton. L'utilisateur ne sait pas forcément quoi faire, ni qu'un clic ferme le bandeau, ni que `graphene --prune-config` existe.

## Objectif

Continuer à signaler les clés inconnues (une faute de frappe ne doit pas passer inaperçue), sans alarmer, et permettre d'agir depuis l'interface.

## Décisions actées

- **Signalement conservé** : une clé inconnue reste signalée.
- **Bandeau d'information** : quand toutes les erreurs sont des clés inconnues, le bandeau prend une couleur neutre du thème et dit que la clé est ignorée. Il a un bouton **Voir**, qui ouvre les réglages, et un **×**.
- **Autres erreurs** : valeur invalide ou erreur de syntaxe restent en rouge.
- **Suppression** : un bouton **Supprimer** par clé inconnue dans les réglages. Pas de suppression directe depuis le bandeau (une faute de frappe se corrige, une clé peut venir d'une version plus récente).
- **Pas de « Ne plus signaler »** pour l’instant : le bandeau revient à chaque lancement tant que la clé est dans le fichier.
- **Tous les fichiers** : le bouton **Supprimer** vaut pour `config.toml`, `keybindings.toml`, `triggers.toml`, les thèmes et les profils.
