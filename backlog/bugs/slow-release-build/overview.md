# La compilation en release est trop lente

**Statut** : corrigé, en attente de revue

## Contexte

`cargo run --release` reste bloqué plus de 5 minutes sur les deux dernières unités à
compiler (la bibliothèque et le binaire `graphene`), à chaque essai d'une modification.
Ce n'était pas le cas avant.

Cause identifiée : le commit `be22a66c` (#792, tâche #779) a ajouté
`[profile.release]` dans `Cargo.toml` avec `lto = "fat"` et `codegen-units = 1`, pour
réduire la taille du binaire (61,8 à 48,1 Mo) et la mémoire du serveur (1,5 Mio). Son
message mesurait déjà un build complet passant de 205 à 402 s. Avec ces réglages, chaque
recompilation après une modification refait l'optimisation de tout le programme sur un
seul cœur, sans réutilisation incrémentale.

## Objectif

Essayer une modification avec `cargo run --release` ne doit plus demander plusieurs
minutes.

## Décisions actées

- `release` redevient rapide (compilation incrémentale, sans LTO complète) : 15 s après
  une modification contre 282 s.
- La LTO complète de #779 est conservée pour les binaires publiés (`release.yml`) et les
  benchmarks.
