# Résumé des notes de version

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

La release reprend tels quels tous les changesets dans le changelog. La 0.10.0 compte 70
entrées, dont plusieurs décrivent chacune un morceau d'une même nouveauté (l'assistant IA,
les sessions tmux). Ce qui intéresse vraiment l'utilisateur est noyé dans le détail.

## Objectif

Montrer à chaque version un résumé court et lisible, et laisser le détail complet sur
GitHub pour ceux qui le veulent.

## Décisions actées

- À la release, une skill Claude Code résume, reformule, fusionne et filtre les entrées de
  la version. Le résumé est relu avant le commit.
- Le résumé est écrit dans les cinq langues (anglais, français, espagnol, allemand,
  italien).
- Les changesets et le changelog complet sont en anglais seulement.
- Les changements incompatibles et de sécurité demandent une attention particulière. Ils
  sont aussi fusionnés quand ils sont proches, sans perdre une action demandée à
  l'utilisateur ni affaiblir la gravité d'une faille.
- L'application affiche le résumé seul, avec un lien vers GitHub pour le détail complet.

- `CHANGELOG.fr.md`, `.es`, `.de` et `.it` sont supprimés. `CHANGELOG.md`, en anglais,
  reste seul.
- La release GitHub et `CHANGELOG.md` montrent le résumé puis le détail complet, replié
  sur la page de release.
- Les 16 versions déjà publiées reçoivent un résumé rétroactif, relu dans les cinq
  langues. Leurs entrées détaillées ne gardent que l'anglais.
- Le résumé est groupé par type de changement, comme la page actuelle.
- La skill est lancée à la main après le script de release, qui est refusée en CI sans
  résumé.
