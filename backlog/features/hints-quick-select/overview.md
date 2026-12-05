# Hints / quick select

**Statut** : tâches créées — voir [technical.md](technical.md)

## Contexte

Pour récupérer une URL, un chemin, un hash git ou une adresse IP affiché à l'écran, il faut aujourd'hui le sélectionner à la souris. Kitty (hints), WezTerm (quick select) et Alacritty (hints) proposent un mode où chaque élément reconnu reçoit une étiquette courte : taper l'étiquette le copie, l'ouvre ou l'insère au prompt.

## Objectif

Permettre de copier, ouvrir ou insérer au prompt un élément visible à l'écran au clavier, en quelques touches, sans souris.

## Décisions actées

### Entrée dans le mode

- Raccourci par défaut : `Ctrl+Shift+Space`, modifiable comme les autres raccourcis.
- Le mode porte sur l'**écran visible** du panneau actif seulement. `Esc` le quitte sans rien faire.

### Cibles

Reçoivent une étiquette par défaut :

- les URL détectées et les liens OSC 8 ;
- les chemins de fichiers, avec les mêmes règles que les [chemins cliquables](../clickable-file-paths/overview.md) : fichiers existants seulement, avec ou sans `:ligne[:colonne]`, aucun dans une session SSH ;
- les hash git (7 à 40 caractères hexadécimaux) ;
- les adresses IPv4 et IPv6, les UUID ;
- les nombres d'au moins 4 chiffres (PID, ports, identifiants).

L'utilisateur peut ajouter ses propres motifs (expressions régulières), dans le fichier de configuration et dans la fenêtre des réglages.

### Étiquettes

- Formées des lettres de la rangée de repos (`a s d f j k l ...`) : une lettre si possible, deux sinon.
- Les plus courtes vont aux éléments les plus bas, donc les plus récents.
- L'alphabet est réglable.

### Choix de l'action

- Taper une étiquette ouvre un petit menu près de l'élément : **Copier** (`c`), **Ouvrir** (`o`), **Insérer** (`i`). `Entrée` lance l'action par défaut, Copier.
- **Ouvrir** n'est proposé que pour une URL ou un chemin ; un chemin s'ouvre selon les règles des chemins cliquables.
- **Insérer** écrit le texte au prompt du shell ; hors prompt (commande en cours, programme plein écran), il est envoyé au programme actif comme un collage.
- Le mode se ferme après l'action.

### Sélection multiple

- Une étiquette suivie d'`Espace` coche l'élément sans agir ; on peut en cocher plusieurs.
- Une étiquette suivie d'`Entrée` (ou `Entrée` seule s'il y a des éléments cochés) ouvre le menu d'action pour tout l'ensemble.
- Copier et Insérer joignent les éléments par un espace ; Ouvrir ouvre chacun.

## Dépend de

- [Chemins de fichiers cliquables](../clickable-file-paths/overview.md) : la détection des chemins et leur ouverture viennent de cette feature, à livrer avant (ou les chemins arrivent dans les hints une fois celle-ci livrée).

## Liens

- [Raccourcis modaux et enchaînés](../modal-keybindings/overview.md) : le mode hints peut devenir un mode parmi d'autres, sans en dépendre.
