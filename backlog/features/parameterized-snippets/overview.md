# Snippets paramétrés

**Statut** : tâches créées — voir [technical.md](technical.md)

## Contexte

On retape souvent les mêmes commandes longues en ne changeant que quelques valeurs. Warp propose des Workflows : des commandes enregistrées avec des paramètres, cherchées puis remplies avant d'être insérées. Graphene a déjà une palette de commandes avec recherche floue et un éditeur de prompt.

## Objectif

Enregistrer des commandes avec des paramètres (`git rebase -i HEAD~{{n}}`, `docker exec -it {{container}} sh`), les retrouver dans la palette, remplir leurs champs, puis insérer la commande au prompt sans l'exécuter. Les snippets peuvent être globaux ou propres à un projet, pour être partagés avec une équipe.

## Décisions actées

### Stockage

- `config.toml` ne porte que les réglages de la feature, jamais de snippet.
- Snippets globaux : un répertoire `snippets/` dans le dossier de configuration. Chaque
  fichier contient un ou plusieurs snippets ; les sous-dossiers sont libres, pour
  organiser comme on veut. Tout est chargé récursivement.
- Snippets projet : un répertoire `.graphene/snippets/`, même format, chargé
  récursivement.

### Découverte des snippets projet

- Depuis le dossier courant du pane, Graphene remonte jusqu'à la racine et charge
  **tous** les `.graphene/snippets/` rencontrés (il ne s'arrête pas au premier).
- Conflit de noms : le plus proche du dossier courant gagne (projet le plus proche,
  puis parents, puis global). Deux snippets sont le même dès qu'ils ont le même nom,
  quel que soit leur sous-dossier.

### Contenu d'un snippet

- Nom : par défaut le nom du fichier (sans extension), remplacé par le champ `name`
  quand il est donné. Dans un fichier à plusieurs snippets, `name` est obligatoire :
  un snippet sans `name` y est ignoré et signalé par un avertissement dans l'éditeur.
- Commande (multi-ligne possible), description, tags.
- Optionnels : auteur, URL, mail.
- Date de dernière modification : mise à jour par l'éditeur à chaque enregistrement ;
  à la main, l'utilisateur la remplit ou la laisse vide.
- Paramètres `{{nom}}` avec valeur par défaut et aide optionnelles, déclarées dans le
  snippet. Un nom répété dans la commande n'est rempli qu'une fois.

### Accès et insertion

- Les snippets apparaissent dans la palette de commandes (recherche floue sur nom,
  description, tags) ; un raccourci dédié ouvre la palette filtrée sur les snippets.
- Choisir un snippet ouvre un formulaire : un champ par paramètre (défaut pré-rempli,
  aide en petit), aperçu de la commande en direct ; `Entrée` insère. Un snippet sans
  paramètre est inséré directement.
- Raccourci de la palette filtrée sur les snippets : `Ctrl+Shift+S`.
- Au prompt du shell, la commande est insérée à la position du curseur, le texte
  existant est gardé. Jamais exécutée.
- Hors du prompt (vim, ssh sans intégration, programme en cours), le texte rempli est
  envoyé au programme comme un collage, sans `Entrée`. Un snippet multi-ligne envoyé à
  un programme sans collage protégé part tel quel : ses lignes s'exécutent, comme pour
  un collage ordinaire.

### Éditeur graphique

- Une section **Snippets** dans l'onglet réglages.
- Crée et édite snippets, fichiers et répertoires.
- Montre l'arbre global et ceux des projets trouvés depuis le dossier courant des
  onglets et panes ouverts ; peut créer un `.graphene/snippets/` dans le dossier
  courant.
- L'utilisateur peut ajouter un dossier à la main : un dossier de projet (son
  `.graphene/snippets/` est édité) ou directement un dossier de snippets. Il est retenu
  dans la config pour l'éditeur ; ses snippets ne sont proposés dans la palette que si
  le dossier courant du pane est dessous.
