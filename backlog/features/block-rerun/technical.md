# Conception technique : relancer un bloc

Produit : [overview.md](overview.md). Suppose la barre d'en-tête de
[block-header-details](../block-header-details/technical.md) livrée.

## État actuel

- `Pane::execute_command` ([pane.rs](../../../src/terminal/pane.rs), l. 988) lance déjà une
  commande pour l'utilisateur : `STASH_LINE`, attente du signal `stashed`, collage, puis
  retour de la ligne tapée au prompt suivant
  ([run.rs](../../../src/timeline/run.rs)). Les refus (pas au prompt, caractère caché,
  plusieurs lignes sans collage encadré, shell incapable) viennent de
  `answer::execution` ([answer.rs](../../../src/assistant/answer.rs), l. 314-344).
- `Block` porte `command`, `directory`, `host`, `opened`, `closed`, `bookmark`
  ([timeline/mod.rs](../../../src/timeline/mod.rs), l. 92-133).
- `Journal::patch` remplace une plage d'octets du journal du serveur
  ([journal.rs](../../../src/mux/journal.rs), l. 233), déjà utilisé par le lecteur
  ([pty.rs](../../../src/terminal/pty.rs), l. 505).
- `notify` sert déjà au rechargement de la configuration
  ([watcher.rs](../../../src/config/watcher.rs)). Aucune lecture de `.gitignore`.

## Relance unique

Action `RerunBlock` ([input/mod.rs](../../../src/input/mod.rs)), sans raccourci par défaut,
dans le menu du bloc, la palette et la barre d'en-tête. Elle vise un seul bloc : le dernier
visé par `block_actions::targets`. Le lancement passe par `execute_command`.

Indisponible, avec la raison, quand :

- un refus de `answer::execution` s'applique ;
- `command` est vide, ou le statut est `Empty` ou `Cancelled` ;
- `block.host` diffère de `current.host`.

### Dossier d'origine

Si `block.directory` et `current.directory` sont connus et différents, un dialogue propose
« Dossier d'origine », « Ici » et « Annuler »
([dialog](../../../src/renderer/chrome/dialog.rs)).

« Dossier d'origine » est une parenthèse invisible : aucun `cd` n'apparaît, la commande du
bloc et l'historique restent ceux d'origine, le prompt suivant revient dans le dossier
courant.

1. `STASH_LINE`, puis `stashed` : la ligne est vide.
2. Graphene colle le dossier sur la ligne et envoie une nouvelle séquence
   `ESC [ 59152 u`.
3. Le widget du shell (zsh, bash, fish) garde `PWD` et `OLDPWD`, vide la ligne, change de
   dossier sans hooks quand le shell le permet (`cd -q` en zsh), envoie `cwd` puis
   `entered;ok` ou `entered;fail`, et redessine le prompt.
4. Sur `ok`, Graphene colle la commande et valide. Sur `fail`, il ne lance rien, demande le
   retour de la ligne et affiche un message.
5. Au `precmd`, après le `cwd` de fin et `end`, le shell revient au dossier gardé, restaure
   `OLDPWD` et le code de sortie, puis envoie le `cwd` du nouveau prompt.

`Block::directory` vaut ainsi le dossier d'origine. Les trois scripts annoncent la capacité
par un drapeau `rundir` sur `prompt;run` ; sans lui (shell ouvert avant la mise à jour),
seul « Ici » est proposé.

Alternatives écartées : préfixer `cd … &&` (visible, déplace le shell) ; sous-shell (les
variables exportées par la commande seraient perdues) ; faire lire le dossier au widget sur
le terminal (fragile en fish) ; fichier temporaire (inaccessible à un shell distant).

Les trois scripts lient aussi `ESC [ 59151 u` au retour de la ligne, qu'aucun prompt
suivant ne rend après un `fail`.

Limites : bash ne réévalue pas le prompt depuis `bind -x`, l'en-tête y montre l'ancien
dossier (vérifié sur bash 5.3) ; les hooks de changement de dossier (`direnv`) ne
se déclenchent pas en zsh.

## Relance à chaque changement

Action `WatchBlock`, et `StopWatch` pour l'arrêter. Mêmes conditions que la relance unique,
plus `block.host` et `current.host` absents (local). La question du dossier n'est pas
posée : chaque exécution a lieu dans le dossier du bloc, par la parenthèse ci-dessus.

### Boîte de démarrage

Deux champs : dossier surveillé (prérempli avec `block.directory`, à défaut le dossier
courant) et motifs ignorés en plus de `.gitignore` (vide, syntaxe `.gitignore`, zone de
texte, un motif par ligne). `Entrée` démarre depuis le champ du dossier et ajoute une ligne
dans les motifs, où `Ctrl+Entrée` démarre : première exécution immédiate. Nouvelle boîte dans
`renderer/chrome/`, sur le modèle de `name_box` qui n'a qu'un champ.

### Surveillance

- Nouveau module `terminal/watch.rs` (famille `terminal`) : état pur (en attente, en cours,
  changement en attente, dernier statut) et fil `watch-files`, un par surveillance, arrêté
  avec elle.
- Nouvelle dépendance `ignore` (`cargo add ignore`) pour les règles `.gitignore` ; `.git`
  est toujours exclu.
- Linux : une surveillance non récursive par dossier non ignoré, les dossiers créés sont
  ajoutés. Écarté : récursif puis filtrage, qui consomme des watches inotify sur `target/`
  ou `node_modules/`.
- macOS : surveillance récursive (FSEvents) et filtrage des événements.
- Rafale regroupée sur 200 ms, puis `UserEvent::Watch(PaneId, id, Signal)` ; le fil est dans
  `terminal/watch/files.rs`, l'état pur dans `Timeline::watch`.
- La surveillance s'arrête sur tout effacement de l'écran principal, y compris émis par la
  commande surveillée.
- Pendant l'exécution, les changements donnent une seule relance après `end`.
- Échec de surveillance (limite inotify, dossier supprimé) : arrêt avec un message.

Une commande qui écrit dans un fichier surveillé et non ignoré (formateur) se relance en
boucle : à dire dans le guide ; l'arrêt et les motifs ignorés sont le recours.

### Arrêt

Bouton de l'indicateur, `StopWatch`, toute saisie de l'utilisateur dans le panneau (clavier,
collage, méthode de saisie, dépôt de fichier, diffusion, `graphene ctl send-*`), changement
d'hôte, `clear`, fermeture du panneau. Les réponses du terminal au programme ne comptent pas :
l'arrêt se branche sur ces chemins, pas sur `Terminal::write`. La surveillance n'est pas
enregistrée : elle s'arrête au détachement et à la restauration.

### Un seul bloc

Quand l'exécution suivante envoie `start`, la timeline retire le bloc précédent de la
surveillance, qui est toujours son dernier bloc terminé. Le lecteur retire la plage
`opened..closed` du journal (`Journal::patch` avec un contenu vide), pour qu'un rattachement
ne le fasse pas revenir, et décale les positions des blocs suivants.

Le nouveau bloc reprend le pli. Un bloc marqué d'un signet n'est jamais retiré, ni le bloc
d'origine.

Alternative écartée : réécrire la sortie dans le bloc existant, alors qu'un bloc terminé est
figé dans son propre `Term` et que le journal ne pourrait pas le rejouer.

### Indicateur

Élément de la barre d'en-tête du bloc surveillé, avec un bouton d'arrêt. La barre existe
pour ce bloc même si tous ses éléments sont masqués.

### Notifications

Pour une exécution surveillée, `CommandFinished` ne notifie que si le statut passe de
succès à échec ou l'inverse, avec le seuil de durée habituel. Les notifications de
déclencheurs et de programmes ne changent pas.

## Effets de bord

- Chaque exécution est une vraie commande : elle entre dans l'historique du shell selon
  ses réglages.
- [block-history](../block-history/technical.md) enregistrera chaque exécution, retirée ou
  non de l'écran.

## Configuration et réglages

`blocks.rerun_button` (`true`), avec son contrôle dans la section « Blocs » des réglages,
`config.default.toml` et les pages de configuration.

## Tests

- Disponibilité des actions : hôte, commande vide, statut, refus.
- Scripts shell : parenthèse de dossier (ok, échec, `OLDPWD`, code de sortie), dans les
  trois shells.
- État de surveillance : regroupement, changement pendant l'exécution, arrêts.
- Filtrage des chemins : `.gitignore`, motifs ajoutés, `.git`.
- Timeline et journal : retrait du bloc précédent, signet conservé, rejeu.
- Notifications : changement de statut seulement.
- Boîte, dialogue, indicateur : formes dessinées et zones de clic.

## Documentation

`docs/*/command-blocks.md`, `configuration.md`, `keybindings.md`, `README.md`,
`README.fr.md`, `docs/dev/` (`threads.md`, `modules.md`, `command-blocks.md`, signal
`entered`).

## Découpage en tâches d'implémentation

- [#684](https://github.com/marmotz/graphene-term/issues/684) : Relance unique : menu, palette, bouton, réglage
- [#685](https://github.com/marmotz/graphene-term/issues/685) : Relance dans le dossier d'origine
- [#686](https://github.com/marmotz/graphene-term/issues/686) : Relance à chaque changement
- [#687](https://github.com/marmotz/graphene-term/issues/687) : Un seul bloc pendant la surveillance
