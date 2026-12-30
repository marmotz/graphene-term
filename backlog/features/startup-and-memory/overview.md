# Démarrage plus rapide et mémoire réduite

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

D'anciennes mesures donnaient 461 ms au démarrage et 140 Mo au repos, contre 230 ms et
39 Mo pour Alacritty. Elles ont été retirées de `docs/dev/development.md` (bug
`readme-outdated`) : il faut les refaire avant de s'y fier.

## Objectif

Savoir où passent la mémoire et le temps de démarrage, puis réduire les deux.

## Décisions actées

- La feature couvre les nouvelles mesures, le profilage, les réductions et le suivi des
  régressions.
- La mémoire au repos passe avant le temps de démarrage.
- La mémoire visée est celle au repos, puis le pic sous charge. La compression de
  l'historique reste dans [compressed-scrollback](../compressed-scrollback/overview.md).
- Objectifs fixés après profilage ([mesures](../../../docs/dev/performance.md)), sur la machine de
  référence avec configuration vide : mémoire au repos ≤ 100 Mio (prioritaire), sous charge
  ≤ 130 Mio, première image ≤ 220 ms, DOOM-fire ≥ 3700 fps.
- Les régressions sont suivies avec `scripts/benchmark-terminals.py`, lancé à la main à
  chaque release sur la même machine, résultats versionnés. Pas de seuil en CI.
- Les mesures et les optimisations portent sur Linux. Les autres plateformes profitent des
  gains communs.
- Les compromis (fonction, qualité d'affichage, latence à la première utilisation) sont
  décidés au cas par cas, quand le profil les révèle.

## Features qui en dépendent

[compressed-scrollback](../compressed-scrollback/overview.md) dépend des mesures de cette
feature.
