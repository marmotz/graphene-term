# Un fichier déposé sur la fenêtre est ignoré

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

Déposer un fichier sur la fenêtre ne fait rien, sauf si le panneau de l'assistant est
ouvert : il sert alors de pièce jointe (`drop_on_assistant`,
`src/app/assistant_panel.rs:563`). Beaucoup de terminaux insèrent le chemin du fichier.

Sous Wayland, Graphene ne reçoit aucun fichier déposé, ni pour le terminal ni pour
l'assistant (`docs/en/assistant.md`).

## Objectif

Déposer un fichier ou un dossier sur un terminal insère son chemin.

## Décisions actées

- **Plateformes** : X11, macOS et Wayland. Wayland fait partie de ce bug, même si la
  bibliothèque de fenêtrage actuelle ne le prend apparemment pas en charge. La limite
  documentée pour les images de l'assistant disparaît avec.
- **Insertion** : le chemin est protégé pour le shell et inséré comme un collage, sans
  être exécuté, suivi d'une espace. Plusieurs fichiers : chemins séparés par une espace.
- **Destinataires** : les mêmes que pour un collage (panneau actif, ou tous les panneaux
  visés par la saisie groupée).
- **Assistant ouvert** : le focus décide. Saisie de l'assistant active : pièce jointe,
  comme aujourd'hui. Terminal actif : chemin inséré.
- **SSH** : le chemin local est inséré quand même, sans détection (utile pour `scp`).
- **Champ ou fenêtre ouverts** (palette, recherche, renommage, réglages, export) : le
  dépôt est ignoré. L'aide ouverte à côté ne bloque pas.
- **Nom avec caractères de contrôle** : ce fichier n'est pas inséré (avertissement dans le
  journal), les autres le sont.
