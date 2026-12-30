# Conception technique : démarrage et mémoire

Produit : [overview.md](overview.md).

La feature se fait en quatre temps : corriger la mesure, mesurer et profiler, réduire, puis
suivre. Les réductions de la partie 3 sont des hypothèses tirées du code : chacune n'est
gardée que si le profil de la partie 2 montre un gain.

## 1. Corriger la mesure (`scripts/benchmark-terminals.py`)

### Le serveur n'est pas compté

Les programmes tournent dans le serveur de multiplexage, lancé par un double `fork`
(`src/mux/client.rs:133`) : il est rattaché à `init`. `terminal_tree` ne suit que les
descendants du processus lancé, donc « Memory idle » et « Memory under load » omettent le
serveur, ses grilles et son historique.

Retenu : mesurer la fenêtre et le serveur, et publier le total avec le détail de chacun.

- Le serveur est le processus `--mux` apparu après le lancement, dont l'exécutable est le
  binaire mesuré.
- Son PSS s'ajoute à celui de la fenêtre, programme de mesure exclu (déjà géré par
  `is_payload`).
- Le script attend la fin du serveur entre deux essais (il s'arrête quand il n'a plus rien,
  `src/mux/server/mod.rs:633`).
- Le binaire construit par le script est un build `dev`, avec son propre dossier
  `graphene-dev` (`src/config/paths.rs`). Si un serveur `dev` écoute déjà, le script
  s'arrête avec un message au lieu de mesurer un processus réutilisé. Un Graphene installé
  ne gêne pas.

Écarté : changer `XDG_RUNTIME_DIR` pour isoler le serveur, car le socket Wayland s'y
trouve aussi.

### Démarrage

La durée de `graphene -e true` mêle démarrage, sortie du programme et fermeture de la
fenêtre.

Retenu : garder cette colonne pour comparer les terminaux, et ajouter pour Graphene les
étapes de `RUST_LOG=graphene::perf=debug` (`src/perf.rs`), lues sur la sortie d'erreur avec
un programme qui reste ouvert. La valeur suivie est `first frame drawn after PTY output`,
et les étapes intermédiaires sont enregistrées dans le JSON.

Écarté : filmer l'écran ou interroger le compositeur, trop dépendant de la session.

## 2. Mesurer et profiler

Profilage avec des outils externes, sans code ajouté à Graphene :

| Question | Outil |
|---|---|
| Où est la mémoire résidente (bibliothèques, pilote, tas) | `/proc/<pid>/smaps`, groupé par fichier |
| Qui alloue sur le tas, repos et charge | `heaptrack`, sur la fenêtre et sur le serveur |
| Où passe le temps de démarrage | marques `graphene::perf`, puis `perf record` |

Le profil est fait sur un build release avec symboles, au repos puis avec le flux
`shakespeare.txt`. Le résultat est écrit dans `docs/dev/performance.md` (répartition,
méthode, machine), ajouté à `docs/dev/README.md`. L'objectif chiffré est fixé à ce moment
et noté dans l'overview.

## 3. Pistes de réduction (à confirmer par le profil)

Mémoire, prioritaire :

| Piste | Constat dans le code | Coût possible |
|---|---|---|
| `MemoryHints::MemoryUsage` sur le périphérique GPU | `DeviceDescriptor::default()` prend `Performance` (`src/renderer/mod.rs:699`) | débit d'affichage |
| Ne charger que le backend utile | Vulkan puis GL sous Linux (`src/renderer/mod.rs:530`) ; pèse surtout sur les bibliothèques chargées | compatibilité, transparence |
| Parser une langue à la demande | `BUNDLES` construit toutes les langues au premier usage (`src/i18n.rs:1963`), de même les formateurs ICU (`src/i18n.rs:2136`) | aucun |
| Réutiliser la base de polices | `FontSystem::new()` rescanne les polices pour l'interface egui (`src/app/egui.rs:118`, `src/app/application.rs:857`), hors démarrage | aucun |
| Tampons du serveur et de la fenêtre sous charge | à établir avec `heaptrack` | selon le tampon |
| Profil release (`lto`, `codegen-units`, `strip`) | aucun profil dans `Cargo.toml` | durée de compilation, traces moins lisibles |

Démarrage :

| Piste | Constat dans le code |
|---|---|
| Lancement du serveur | `Host::connect` précède les polices et le shell (`src/app/application.rs:598`), avec une attente par pas de 5 ms |
| Scan des polices système | `Glyphs::new` (`src/app/application.rs:614`), déjà en parallèle du GPU (`gpu_alongside`, ligne 244) |
| Initialisation GPU | instance, adaptateur et périphérique, déjà chronométrés |

Chaque piste retenue donne une tâche, avec la mesure avant et après. Un compromis visible
(fonction, qualité, latence) est soumis à l'utilisateur avec ses chiffres. L'historique
compressé reste hors de cette feature.

## 4. Suivi à chaque release

- Sur la même machine, avant le tag :
  `scripts/benchmark-terminals.py run --terminals graphene --out docs/dev/benchmarks/<version>.json`.
- Les autres terminaux sont comparés ponctuellement, pas à chaque release.
- Nouvelle sous-commande `compare <ancien.json> <nouveau.json>` : tableau des écarts en
  pourcentage, avec un avertissement si la machine diffère. Pas de seuil bloquant.
- L'étape est ajoutée à `docs/Release.md` et à la section **Releases** de
  `docs/dev/development.md`. `scripts/changeset.mjs release` ne change pas : la mesure
  ouvre des fenêtres et dure plusieurs minutes.

## Conséquences

- La mémoire publiée augmente avec la correction : les anciens 140 Mo ne sont pas
  comparables.
- `render` doit accepter les anciens JSON, sans le détail fenêtre et serveur.
- Tests : `tests/benchmark_script.rs` et `tests/fixtures/benchmark-results.json` couvrent la
  détection du serveur, la somme des PSS, la lecture des marques et `compare`.
- Aucun changement visible pour l'utilisateur dans les parties 1, 2 et 4
  (changeset `none`) ; les gains de la partie 3 sont des changesets `performance`.

## Découpage en tâches d'implémentation

1. [#626](https://github.com/marmotz/graphene-term/issues/626) : Compter le serveur dans la mémoire mesurée.
2. [#628](https://github.com/marmotz/graphene-term/issues/628) : Enregistrer les étapes du démarrage.
3. [#630](https://github.com/marmotz/graphene-term/issues/630) : Comparer deux résultats et suivre chaque release.
4. [#634](https://github.com/marmotz/graphene-term/issues/634) : Profiler et fixer les objectifs.
5. [#776](https://github.com/marmotz/graphene-term/issues/776) : Demander des indications mémoire économes au périphérique GPU.
6. [#777](https://github.com/marmotz/graphene-term/issues/777) : Analyser une langue à sa première utilisation.
7. [#778](https://github.com/marmotz/graphene-term/issues/778) : Libérer la file de sortie du serveur une fois vidée.
8. [#779](https://github.com/marmotz/graphene-term/issues/779) : Régler le profil release.
9. [#780](https://github.com/marmotz/graphene-term/issues/780) : Réduire le tampon de mise à jour synchronisée de chaque panneau.
