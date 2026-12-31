# Partager un bloc sans ses secrets

**Statut** : tâches créées — voir [technical.md](technical.md)

## Contexte

L'export d'un bloc copie la sortie telle quelle, avec les jetons, les mots de passe et les
chemins personnels qu'elle contient. L'assistant sait déjà masquer des secrets avant un
envoi.

## Objectif

Partager une sortie sans devoir la relire ligne par ligne.

## Décisions actées

- La fenêtre d'export propose « Masquer les secrets », pour tous les formats (PNG compris),
  avec l'effet visible dans l'aperçu.
- Activée à la première ouverture, puis le dernier choix est mémorisé, comme le format. Une
  mention courte rappelle que la détection ne trouve pas tout et qu'il faut relire l'aperçu.
- Une case séparée « Masquer mon identité » masque l'utilisateur, la machine et le dossier
  personnel. Désactivée à la première ouverture, puis mémorisée.
- Dans l'aperçu, on peut rétablir un masque (clic) ou masquer à la main un passage
  sélectionné. Ces corrections ne valent que pour l'export en cours.
- Le masquage reste limité à la fenêtre d'export : la copie directe d'un bloc ne change pas.
- La détection des secrets est partagée avec l'assistant, pour que les deux évoluent
  ensemble.

## Ordre des features

- [presentation-mode](../presentation-mode/overview.md) dépend de cette feature.
- [session-recording](../session-recording/overview.md) dépend de cette feature.
