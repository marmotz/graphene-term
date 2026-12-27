# Partager un bloc sans ses secrets

**Statut** : à concevoir

## Contexte

L'export d'un bloc copie la sortie telle quelle, avec les jetons, les mots de passe et les
chemins personnels qu'elle contient. L'assistant sait déjà masquer des secrets avant un
envoi (`src/assistant/secrets.rs`).

## Objectif

Partager une sortie sans devoir la relire ligne par ligne.

## Propositions (à valider)

- Une option « Masquer les secrets » dans la fenêtre d'export, pour tous les formats, avec
  l'effet visible dans l'aperçu.
- Masquer aussi, au choix, l'utilisateur, la machine et le dossier personnel.
- Rétablir ou masquer un passage à la main dans l'aperçu.
- Sortir la détection de `src/assistant/`, pour la partager.

## Questions ouvertes

- Activée par défaut ? Le risque est de laisser croire que tout est trouvé.
