# Duplicated and inconsistent private directory logic

**Statut** : tâches créées — voir [technical.md](technical.md)

## Contexte

Deux implémentations créent un dossier privé, avec des garanties différentes :

- `config::paths::create_private_dir` (`src/config/paths.rs:106`) crée le dossier puis
  applique `chmod 0700`, sans vérifier son propriétaire ;
- `shell_integration::private_dir` (`src/shell_integration.rs:202`) vérifie que le
  dossier existant est un dossier, appartient à l'utilisateur et n'est pas inscriptible
  par d'autres.

De plus, `shell_integration::root_dir` (`src/shell_integration.rs:99`) recalcule le
dossier runtime, ce que fait déjà `config::paths::runtime_dir_from`.

Les deux visent le même dossier (`$XDG_RUNTIME_DIR/graphene`), mais les deux calculs
peuvent diverger : `runtime_dir_from` ignore un `XDG_RUNTIME_DIR` relatif, et
l'ignore sur macOS ; `root_dir` ne fait ni l'un ni l'autre.

Conséquence de sécurité (ancien bug `runtime-dir-fallback-owner-check`, fusionné ici) :
sans `XDG_RUNTIME_DIR` (macOS, Linux sans session systemd), le dossier runtime est
`$TMPDIR/graphene-<uid>` ou `/tmp/graphene-<uid>`, et contient le socket et le verrou
du mux. Comme `create_private_dir` ne vérifie ni le propriétaire ni les liens
symboliques, un autre utilisateur local qui crée ce chemin en premier peut provoquer
un déni de service, ou un `chmod` sur une cible inattendue via un lien symbolique.

## Objectif

Une seule fonction de dossier privé, avec les garanties les plus strictes, et un seul
calcul du dossier runtime, utilisés partout.

## Décisions actées

- **Un seul calcul du dossier runtime** : celui de `config::paths::runtime_dir_from`
  fait foi ; l'intégration shell écrit ses scripts dans ce même dossier.
- **Une seule règle de dossier privé**, pour le mux comme pour l'intégration shell :
  - dossier absent : créé en `0700` ;
  - dossier existant, à l'utilisateur mais trop ouvert (ex. `0755` laissé par une
    ancienne version) : repassé en `0700`, sans erreur ;
  - lien symbolique, ou dossier d'un autre utilisateur : refusé.
- **Refus visible** : en cas de refus, chaque usage garde sa dégradation actuelle
  (shell sans intégration, mux indisponible), et la fenêtre affiche un bandeau qui
  nomme le dossier et la raison, comme le bandeau existant des erreurs de
  configuration.
