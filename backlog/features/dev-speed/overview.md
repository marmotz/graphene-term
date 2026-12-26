# Accélérer le développement des features

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

Les développements de features sont devenus nettement plus longs avec la taille du
projet (environ 208 000 lignes de Rust, 3 950 tests). Constats du 2026-12-26 :

- Sur une copie propre de HEAD : `check` incrémental 5 s, `clippy` 25 s, compilation des
  tests 15 s, exécution des tests 42 s, build à froid 117 s. La compilation n'est pas le
  principal problème.
- En moyenne 24 fichiers et 1 660 lignes ajoutées par commit (194 commits sur 2 mois).
- `src/settings/view/mod.rs` fait 7 103 lignes, dont environ 5 400 de tests.
- Docs traduites et `README.fr.md` : environ 6 % des lignes ajoutées.
- Sessions passées : 201 des 679 écritures de docs traduites réécrivaient un fichier déjà
  écrit dans la même session (majorant : une modification en plusieurs passes compte aussi).
- Sous-agents liés à `implement-issue` : contexte médian de 103 000 tokens au démarrage,
  175 000 au maximum.

## Objectif

Réduire le temps et le contexte consommés par le développement d'un ticket, sans réduire
la qualité ni la couverture des docs et des tests.

## Décisions actées

- **Tests toujours séparés du code** : les tests unitaires vont dans un fichier voisin
  (`mod tests;`), et non dans le fichier du code. La règle est inscrite dans `AGENTS.md`
  et tous les tests inline existants sont migrés en une fois, quand aucune branche n'est
  en cours pour éviter les conflits.
- **Traductions en fin de ticket** : pendant le développement d'un ticket, les docs, le
  README, la doc de dev et les textes d'interface (`i18n/`) sont écrits en anglais
  seulement. La traduction est faite une fois, à la fin de ce même ticket et avant la
  relecture, et le changeset est créé à ce moment-là dans les 5 langues. Avec
  `/implement-issues`, chaque ticket est traduit avant de passer au suivant.
- **Sous-agent au lieu d'un fork** : dans la skill `implement-issues` (dépôt
  `marmotz/skills`), lancer un sous-agent neuf avec un brief complet pour chaque ticket.
- **Chaîne complète moins souvent** : `check` et tests ciblés pendant le développement,
  `clippy` et tous les tests une seule fois à la fin.
