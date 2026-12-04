# Conception technique : redémarrer après l'installation d'une nouvelle version

Voir [overview.md](overview.md).

## Existant

- Le quick terminal ne se termine jamais depuis l'interface : `Action::Quit` passe par
  `request_close(Target::Window)` (`src/app/keyboard.rs:35`), et `Session::end_window`
  (`src/app/application.rs:597`) le masque et le réinitialise. Son socket ne connaît que
  `toggle`, `show`, `hide` (`src/quick_terminal/mod.rs:28`).
- La première fenêtre d'une version plus récente fait passer le serveur mux sur son
  binaire ; l'`exec` coupe toutes les connexions et les fenêtres deviennent détachées.
  Dans les anciens processus, `disconnected` (`src/mux/client.rs:977`) termine tous les
  panneaux.
- Le lancement d'une fenêtre ordinaire reprend toutes les fenêtres détachées
  (`takes_back_detached`, `src/app/application.rs:1017` ; `pick_detached`,
  `src/terminal/mod.rs:289`), y compris celle de l'ancien quick terminal. Le type est
  pourtant connu : `WindowSnapshot.kind` (`src/state/session.rs:56`) figure dans le blob
  de disposition.
- `current_exe()` est appelé au moment de lancer un processus
  (`src/app/application.rs:1222`, `src/quick_terminal/control.rs:267`,
  `src/mux/client.rs:108`, `src/quick_terminal/autostart.rs:34`). Sous Linux, une fois
  le fichier remplacé, il désigne l'ancien inode (suffixe ` (deleted)`).

## Détection (`src/update/installed.rs`)

- Au démarrage, mémoriser le chemin stable de l'exécutable (règle d'`executable_from`,
  `src/quick_terminal/autostart.rs:64` : `$APPIMAGE`, sinon `current_exe()`) et son
  identité (`dev`, `ino`, taille, `mtime`). Tous les appels à `current_exe()` ci-dessus
  utilisent ce chemin.
- Comparer l'identité toutes les 60 s (échéance ajoutée dans `about_to_wait`), à la prise
  de focus et à l'affichage du quick terminal.
- Si elle a changé, lancer `<chemin> --version` dans un thread, lire `graphene <semver>`
  et signaler au thread UI une version strictement supérieure à la sienne. Un échec
  (fichier en cours d'écriture) est journalisé en `debug` et retenté à l'échéance
  suivante.
- Indépendant de `updates.check` : aucun accès réseau.

Alternatives écartées : surveillance par `notify` (les paquets remplacent par renommage,
il faudrait surveiller le dossier, par exemple `/usr/bin`) ; annonce par la nouvelle
version sur un socket (ne détecte rien tant qu'elle n'est pas lancée).

Hors périmètre : une AppImage téléchargée sous un autre nom.

## Bannière

`Shown::Restart` (`src/renderer/banner.rs:87`), après la configuration et les programmes
locaux, avant l'annonce de mise à jour : « Graphene <version> est installé », actions
« Redémarrer » et « × ». « × » la masque dans ce processus jusqu'à une version encore plus
récente. Clic traité dans `banner_press` (`src/app/geometry.rs`). Textes en anglais et en
français.

## Redémarrage

Le processus enregistre un plan de redémarrage, quitte la boucle d'événements, et le
nouveau processus est lancé après le retour de `run_app` (pour le quick terminal, après
la libération du verrou, `src/app/application.rs:1054`).

| Fenêtre | Avant de quitter | Commande lancée |
|---|---|---|
| Ordinaire, serveur mux | envoi de la disposition, `detach`, fichier de session supprimé | `--attach <id>` |
| Quick terminal, serveur mux | idem | `--quick [--hidden] --attach <id>` |
| Programmes locaux | confirmation si un programme tourne, instantané écrit en `pending-<n>.json` | `--restore-session <fichier>` (`--quick [--hidden]` en plus) |

- `--hidden` si le quick terminal était masqué.
- Le nouveau processus fait passer le serveur sur son binaire par la voie existante
  (`upgradable`, `src/mux/client.rs`), aucun changement de protocole.
- `--attach` sur une fenêtre disparue ou déjà reprise : le processus se termine sans
  ouvrir de fenêtre (aujourd'hui il ouvre un shell neuf).
- `--quick` accepte `--attach` et `--restore-session`.
- `SessionSaver` gagne une suppression de son fichier, pour que le redémarrage ne laisse
  pas une session fermée qui serait restaurée en double.
- Programmes locaux : même dialogue et même réglage `window.on_close` que la fermeture,
  sans le choix « garder en arrière-plan » ; les dossiers et onglets sont restaurés même
  si `window.restore_session` est désactivé.

### Portée : tout Graphene

Il n'y a pas de message entre processus. Quand la connexion au serveur se ferme
(`program_ended`, `src/app/terminal_events.rs:128`) et qu'une version plus récente est
installée (vérification immédiate), la fenêtre n'enlève pas ses panneaux : elle
redémarre elle-même selon le tableau. Cela couvre le clic dans une autre fenêtre et le
lancement manuel de la nouvelle version.

Une nouvelle fenêtre ordinaire peut reprendre les mêmes fenêtres en même temps : le
serveur n'en attache qu'un client, le perdant `--attach` se termine. Pour le quick
terminal, `pick_detached` sans fenêtre demandée ignore les dispositions de type
`WindowKind::Quick` tant qu'un quick terminal écoute sur son socket. Sans quick terminal
actif (après un crash), le comportement actuel est conservé.

Alternative écartée : un message de diffusion dans le protocole mux. L'ancien serveur ne
le connaîtrait pas, et la coupure de connexion suffit.

## Quitter le quick terminal

- `QuickCommand::Quit` (`quit` sur le socket). Les tests qui prennent `quit` pour une
  ligne inconnue (`src/quick_terminal/mod.rs:510`, `src/quick_terminal/control.rs:510`)
  changent de mot.
- `graphene --quick-quit` : envoie `quit` et sort avec 0, y compris si aucun quick
  terminal ne tourne ; ne le démarre jamais, et fonctionne même si `enabled = false`.
- `Action::QuitQuickTerminal` (`quit_quick_terminal`), sans raccourci par défaut,
  disponible seulement dans le quick terminal : palette
  (`src/renderer/chrome/command_palette.rs:180`) et menu contextuel
  (`common_tail`, `src/renderer/chrome/context_menu.rs:131`). `Action::Quit` ne change
  pas.
- Les programmes sont arrêtés, avec le dialogue de fermeture si l'un tourne (le quick
  terminal est alors affiché). Ensuite : `close_window`, sortie de la boucle.
- L'autostart et le raccourci global ne changent pas : le quick terminal revient au
  prochain `--quick-toggle`, à la prochaine session, ou quand une fenêtre le démarre.

## Limites

- La première mise à jour vers la version qui apporte cette fonction n'en profite pas :
  l'ancien processus n'a ni détection ni `quit`.
- Une rétrogradation ne propose rien.

## Tests

- `installed` : identité inchangée, remplacée, version plus ancienne, égale, sortie
  illisible.
- Bannière : priorité, actions, fermeture ; dessin couvert comme les autres bannières.
- Plan de redémarrage : arguments pour chaque ligne du tableau.
- `main.rs` : `--quick-quit`, `--quick --attach`.
- `pick_detached` : fenêtre quick ignorée ou reprise selon la présence du quick terminal.
- `tests/mux_server.rs` / `tests/mux_client.rs` : `--attach` après passage du serveur.
- Actions : disponibilité dans et hors quick terminal.

## Documentation

`docs/{en,fr}/quick-terminal.md`, `tabs-and-panes.md` (mise à jour), `configuration.md`
(bannière, action), `keybindings.md`, index si besoin, `README.md` et `README.fr.md`,
`docs/dev/architecture.md` (module, flux de redémarrage), `config.default.toml` si la
liste des actions y figure, et un changeset `feature`.

## Découpage en tâches d'implémentation

- [#332](https://github.com/marmotz/graphene-term/issues/332) : Chemin stable de l'exécutable et détection d'une version installée
- [#333](https://github.com/marmotz/graphene-term/issues/333) : Quitter le quick terminal
- [#334](https://github.com/marmotz/graphene-term/issues/334) : Reprise d'une fenêtre donnée à la relance
- [#335](https://github.com/marmotz/graphene-term/issues/335) : Bannière « Redémarrer » et redémarrage
- [#336](https://github.com/marmotz/graphene-term/issues/336) : Redémarrage des autres fenêtres après passage du serveur
