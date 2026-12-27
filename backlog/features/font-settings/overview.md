# Réglages de police

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

La configuration propose la famille, la taille, les ligatures et les fonctions OpenType.
L'interligne est fixé dans le code (`line_height`, `src/renderer/glyphs.rs:66`), et rien ne
règle l'espacement, les polices de secours ni les faces du gras et de l'italique.

## Objectif

Adapter le texte à sa vue, à son écran et à sa police.

## Décisions actées

- **Interligne** : multiple de la taille de police, 1,3 par défaut (rendu actuel).
- **Espacement des caractères** : pixels ajoutés ou retirés, 0 par défaut.
- **Polices de secours** : liste ordonnée, essayée avant le secours du système, qui reste
  actif pour les caractères absents de la liste.
- **Gras, italique, gras italique** : on choisit pour chacun une famille et un style.
- **Cadres, blocs et séparateurs Powerline** : tracés par le terminal, sans la police, pour
  rester jointifs. Aucune option pour revenir aux glyphes de la police.
- **Braille, sextants et mosaïques** : restent fournis par la police.
- **Réglages et profils** : chaque nouvelle clé a son contrôle dans la fenêtre des réglages
  et peut être surchargée par un profil.
- **Portée** : la grille des panneaux seulement ; l'interface ne change pas.
- **Bornes** : interligne de 1,0 à 2,0, espacement de -2 à 10 pixels.
- Sans configuration, le rendu du texte ne change pas, hormis les cadres et Powerline.
