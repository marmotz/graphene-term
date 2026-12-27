# Sécurité du projet et des versions publiées

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

- Le dépôt est public, mais sans `SECURITY.md` et avec le signalement privé de GitHub
  désactivé : personne ne sait comment signaler une faille en privé.
- Pas de modèle d'issue.
- Les versions publiées ont des sommes de contrôle, mais rien ne prouve leur provenance.
- Les analyseurs qui lisent la sortie des programmes (sixel, kitty, signaux du shell,
  tmux) n'ont pas de fuzzing, alors qu'ils reçoivent des données non fiables.

## Objectif

Un canal privé pour les failles, des versions vérifiables et des analyseurs éprouvés.

## Décisions actées

### Signalement des failles

- `SECURITY.md` et signalement privé de GitHub activé.
- Ce signalement est le seul canal : aucune adresse e-mail publiée.
- Seule la dernière version reçoit les correctifs de sécurité, livrés dans la version
  suivante, sans rétroportage.
- Modèles d'issue pour un bug et une demande, qui renvoient les failles vers ce canal.

### Versions vérifiables

- Attestation de provenance GitHub pour les fichiers publiés par la CI, vérifiable avec
  `gh attestation verify`. Aucune clé de signature à gérer.
- La documentation d'installation explique comment vérifier un fichier téléchargé.

### Fuzzing des analyseurs

- Cibles `cargo-fuzz` pour les analyseurs sixel, kitty, signaux du shell et tmux.
- Lancées en CI chaque semaine, pas sur les pull requests.
- Un plantage trouvé n'est pas publié : le détail part par e-mail au mainteneur.

## Hors périmètre

- Notarisation de l'app macOS (compte Apple Developer payant) : la documentation
  d'installation reste la solution au blocage du premier lancement.
