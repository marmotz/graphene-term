# Alléger et fiabiliser les traductions

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

- Chaque ticket traduit la documentation, les textes et le changeset en cinq langues. Même
  regroupé en fin de ticket ([dev-speed](../dev-speed/overview.md)), ce coût revient à
  chaque fois.
- Des tests vérifient les textes manquants et la structure du guide, mais pas qu'une page
  anglaise modifiée a été retraduite.
- L'espagnol, l'allemand et l'italien portent une mention « non relu ».

## Objectif

Réduire le travail de traduction par ticket et garantir qu'aucune traduction n'est oubliée.

## Décisions actées

- La traduction reste faite à chaque ticket (la règle de `dev-speed` est conservée), à
  l'aide d'un outil.
- L'outil liste les passages anglais (documentation, textes de l'interface) modifiés par la
  branche ; l'agent du ticket les traduit. L'outil vérifie ensuite qu'aucune langue n'a été
  oubliée.
- L'outil n'appelle pas d'IA lui-même.
- La vérification est locale, sans job CI.
- La notion de « non relu » disparaît partout : les pages et les fichiers de langue sont
  traduits, sans statut de relecture. Les erreurs sont corrigées ensuite par des
  contributions.
