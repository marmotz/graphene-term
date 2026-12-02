# Errors silently ignored with `let _ =`

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

Le code hors tests compte 56 `let _ =`. 22 n'ignorent aucune erreur (20 variables
inutilisées selon la plateforme, 2 valeurs de retour). Les quelque 34 autres écartent un
résultat, souvent volontairement (envoi vers un thread ou une boucle d'événements déjà
arrêtés), mais rarement avec une justification écrite.

Certains échecs réels ne laissent donc aucune trace. Exemple : une copie OSC 52 dans le
presse-papiers qui échoue (`src/app/terminal_events.rs:78`), alors qu'une copie normale
journalise déjà un `warn`. La lecture OSC 52, juste en dessous, avale aussi son erreur
par `.ok()` et répond un texte vide.

## Objectif

Qu'aucune erreur ne disparaisse sans trace : elle est propagée, journalisée, ou ignorée
volontairement avec une justification écrite.

## Décisions actées

- **Périmètre** : les `let _ =` qui écartent un résultat, plus les erreurs avalées sans
  log par `.ok()` ou `unwrap_or_default()`. Hors périmètre : le code de test et les
  `let _ = variable` liés à la compilation par plateforme.
- **Visibilité** : journal uniquement, aucun changement d'interface.
  - `warn` quand une action de l'utilisateur ou d'un programme échoue (ex. copie
    OSC 52) ;
  - `debug` pour un nettoyage ou une opération secondaire.
- **Justification** : toute erreur ignorée volontairement dit pourquoi, en une ligne, y
  compris les envois sur un canal.
- **Garde-fou** : lint `clippy::let_underscore_must_use` au niveau `warn` dans
  `Cargo.toml`, donc bloquant en CI. Chaque exception porte un
  `#[expect(..., reason = "...")]`, qui tient lieu de justification. Les tests sont
  exemptés. Le lint ne couvre pas les `.ok()` : ceux-ci relèvent de la revue.

## Ordre des bugs

- **Après [flat-module-layout](../flat-module-layout/overview.md)** : la réorganisation
  des modules racine déplace une partie des fichiers à corriger ici.
- **Recoupe [cargo-lints-section](../cargo-lints-section/overview.md)** : les deux
  ajoutent des lints à la section `[lints]` de `Cargo.toml`. Pas d'ordre imposé : le
  premier crée la section.
