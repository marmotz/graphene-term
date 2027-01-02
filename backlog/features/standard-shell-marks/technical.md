# Conception technique : marques standard OSC 133 et OSC 7

Voir [overview.md](overview.md).

## Existant

- Les signaux privés (OSC 6973) sont trouvés avant le parseur par `Scanner`
  ([signals.rs](../../../src/timeline/signals.rs)) ; les autres OSC inconnus sont ignorés.
- `Timeline::signal` ([mod.rs](../../../src/timeline/mod.rs), ligne 952) coupe les blocs :
  `Start` détache l'en-tête, `End` la sortie.
- `ssh` coupe la commande en cours à l'entrée dans le shell distant (`Timeline::enter`,
  [ssh.rs](../../../src/timeline/ssh.rs), ligne 499). C'est le précédent de l'imbrication.
- Le dossier vient de `/proc` sur le shell lancé par Graphene (`Terminal::title_dir`,
  [terminal/mod.rs](../../../src/terminal/mod.rs)). Il est juste pour un nushell principal,
  faux dans un shell imbriqué.

## Lecture des séquences

`Scanner::finish` reconnaît en plus, avec ou sans jeton de session, et les rend dans un
nouveau `Chunk::Mark` (pas un `Signal` : aucune `Origin`) :

| Séquence | Marque |
|---|---|
| `133;C[;...]` | début de commande |
| `133;D[;statut[;...]]` | fin de commande (statut facultatif) |
| `7;file://hôte/chemin` | dossier (chemin décodé avec `percent_encoding`) |

`133;A`, `133;B` et OSC 633 sont ignorés. Une marque reçue sur l'écran alternatif est
jetée (les signaux privés, eux, sont mis en attente).

## Règles d'application

Nouveau module `src/timeline/marks.rs` (famille `timeline`), avec son `tests.rs`.

`Timeline` retient :

- `integrated` : un signal privé a été reçu dans ce panneau ;
- `nested: Option<Nested>` : commande du shell intégré (texte, début, durée) pendant
  laquelle des marques ont été découpées.

| Marque | Condition | Effet |
|---|---|---|
| `C` | prompt, `!integrated` ou `nested` | comme `Start`, commande vide |
| `C` | commande en cours et sortie non vide | imbrication : coupe (voir ci-dessous) |
| `C` | autre cas | ignorée |
| `D` | commande en cours, `!integrated` ou `nested` | comme `End`, durée mesurée par Graphene |
| `D` | autre cas | ignorée |

### Ignorer les marques du shell intégré lui-même

fish 4 et powerlevel10k (avec `POWERLEVEL9K_TERM_SHELL_INTEGRATION`) émettent leurs
propres marques dans le shell intégré. Lues telles quelles, elles recasseraient les blocs.

- Leur `C` arrive avant toute sortie : la grille est vide (`content_rows == 0`) juste après
  `start`. Elle est donc ignorée.
- Un shell interne n'émet `C` qu'après son prompt et la commande tapée : la grille n'est
  pas vide.
- Seul un `C` ouvre l'imbrication, jamais un `D`. Le `D` du shell intégré est donc ignoré.

Écartées : lire le processus au premier plan (inutilisable au rejeu et à distance),
désactiver les marques des thèmes depuis nos scripts (fragile, c'est le problème d'origine).

### Première coupe d'une imbrication

Au premier `C`, la grille contient la sortie de la commande externe (`sudo -i`, motd), puis
le prompt et la commande internes. La dernière ligne logique au-dessus du curseur (en
suivant `WRAPLINE`) devient l'en-tête du bloc interne ; le reste devient la sortie du bloc
externe, clos en `Success` comme pour `ssh`. Un prompt sur plusieurs lignes laisse ses
premières lignes dans le bloc externe, pour cette première coupe seulement.

Écartée : lire `133;A` pour délimiter le prompt (contraire à la décision actée).

Les blocs suivants n'ont pas ce découpage : l'en-tête est tout ce qui suit le `D`.

### Sortie de l'imbrication

Au `End` privé avec `nested` ouvert :

- commande interne en cours : close avec le statut reçu ; sinon le prompt interne est clos
  en `Empty` (comme `Timeline::leave`, ligne 525) ;
- la notification `CommandFinished` porte la commande externe et sa durée totale ;
- `nested`, la progression et le dossier marqué sont effacés.

`Cancel`, `Prompt`, `Start` ou `Enter` privés ferment aussi l'imbrication (fin manquée).
`start_at` (rejeu avec trou) efface `nested`.

### Attributs des blocs réduits

- `command` vide : `block_actions::text` prend déjà la dernière ligne d'en-tête.
- Pas d'éditeur riche ni de relance : aucun `prompt` reçu, donc `editing` et `runnable`
  restent faux.
- Blocs imbriqués : `host`, `directory` et `remote_output` hérités du bloc externe, pour ne
  rien changer à la détection des chemins.
- Triggers, pliage, copie, marque-page, export et détection structurée marchent tels quels.

## Dossier (OSC 7)

- Accepté seulement si l'hôte est vide, `localhost` ou `opener::hostname()` (même règle que
  `links::may_open`), et le chemin absolu sans caractère de contrôle.
- Lu seulement si `!integrated`, ou si `nested` est ouvert.
- Rangé dans `current.directory` / `end_directory` comme `Signal::Cwd`, et dans
  `Timeline::marked_dir`.
- `Terminal::title_dir` et `current_dir` rendent `marked_dir` en priorité (titre, nouvel
  onglet), sauf pour tmux. Un dossier où l'on ne peut pas entrer (ex. `/root` après
  `sudo -i`) est écarté au profit de `/proc`.
- La commande de contrôle du serveur mux (`control.rs`) garde `/proc`.

## Réglage

- Clé `scrollback.standard_marks`, booléen, `true` par défaut.
- Contrôle dans la section Défilement ([settings/model.rs](../../../src/settings/model.rs)),
  avec libellé et aide ; `config.default.toml` et les pages de configuration.
- Transmise à `Timeline` comme `set_scrollback`, y compris au rechargement. Coupée, elle
  ignore les marques suivantes et ferme une imbrication ouverte.

## Intégration automatique des sous-shells

Même principe que `ssh` : une fonction des scripts d'intégration enveloppe la commande
tapée. Les scripts redéfinissant les fonctions dans le sous-shell, les imbrications
suivent.

- Signal d'annonce distinct de `ssh-mode`, envoyé avec le jeton du shell appelant et sans
  dialogue : `shell-mode;<id>;<local|container>;<nom en base64>;<jeton du sous-shell>`.
  Puis `enter` avec le nouveau jeton, et `leave` avec celui de l'appelant.
- Deux natures de niveau en plus du distant (`LevelKind`) : **local** (sudo, su, shell
  tapé : garde l'hôte englobant, chemins cliquables sur cette machine) et **conteneur**
  (comme un hôte distant). Un niveau local n'est pas rendu par `Timeline::remote`.
- Code commun : `sub/common.sh` (jetons, `graphene_announce`, `graphene_leave`, paquet,
  `graphene_script <shell> <login>` pour un `sh -c` chez un autre utilisateur ou dans un
  conteneur, en mode éphémère et sans message d'échec) et `sub/inject.sh` (démarrage de
  zsh, bash ou fish), repris par `ssh/bootstrap.sh`.
- Le shell tapé (`sub/graphene-shell`) est lancé directement avec les scripts installés,
  sans `bootstrap.sh`.
- La fonction n'agit que pour un shell interactif sur un terminal : le script répond
  (`check`), sinon la commande tourne telle quelle dans le shell appelant. Une fonction de
  l'utilisateur garde la priorité, `command bash` contourne.
- Le `leave` d'un sous-shell dont la dernière commande est déjà terminée (`exit` de fish,
  qui envoie son `end`) ne crée pas de bloc vide.

| Commande | Formes prises | Transport |
|---|---|---|
| `bash`, `zsh`, `fish` | sans script ni `-c` | lancement direct avec les scripts |
| `sudo` | `-i`, `-s`, `su`, un shell nommé ; `-u` | le shell demandé (ou `su`) avec `-c` et un chargeur court (`graphene_loader`) ; les scripts sont lus dans un dossier de `/tmp` (pas `-i` : il réécrit les arguments) |
| `su` | `su`, `su -`, `su utilisateur` | arguments passés au shell après `--` (`-c` de `su` crée une session et casse le contrôle des tâches) ; `su` de util-linux seulement (reconnu par `--version`), l'utilisateur toujours nommé |
| `docker`, `podman` | `exec -it`, `run -it`, `compose exec` avec bash, zsh ou fish nommé ; option inconnue : commande inchangée ; `run` seulement pour une image présente sans `ENTRYPOINT` | le shell nommé reste la commande et passe la main à `sh -c` (shell simple sans `sh`) |

Réglage : `scrollback.subshell_integration` (défaut `true`), avec son contrôle. Coupé,
Graphene écrit le fichier `subshells-off` à côté des scripts, que chaque wrapper cherche à
chaque commande : l'effet vaut aussi pour les shells déjà ouverts. `graphene-ssh` le
transmet à l'hôte.

`sudo` demande la même commande que celle tapée (shell ou `su`), pour que `sudoers`
l'autorise pareil, et sa ligne de commande reste courte : elle est journalisée.

Les scripts sont installés sans leurs lignes de commentaire : le paquet voyage dans un seul
argument, limité à 128 Kio par Linux (75 Ko mesurés pour un conteneur).

Limites : `sudo docker` reste sans intégration ; une règle `sudoers` qui fixe aussi les arguments refuse le chargeur ; un conteneur
sans `base64` ou un `sh` demandé reste sans intégration (repli sur les marques) ; le jeton
du sous-shell est visible dans `ps` pour les transports `sh -c`, comme pour `ssh` (le
shell tapé le reçoit par l'environnement). Un fichier de démarrage qui remplace le shell
(`exec fish`) laisse le niveau sans blocs. Dans zsh et bash, `command -v bash` rend le nom
de la fonction et non le chemin. Avec `su -`, le shell de connexion qui lance le chargeur
lit les fichiers de connexion, puis le shell intégré les relit.

Tâches :

1. [#824](https://github.com/marmotz/graphene-term/issues/824) Socle (signal, niveaux) et shell tapé à la main.
2. [#825](https://github.com/marmotz/graphene-term/issues/825) `sudo` (dépend de 1).
3. [#826](https://github.com/marmotz/graphene-term/issues/826) `su` (dépend de 1).
4. [#827](https://github.com/marmotz/graphene-term/issues/827) `docker` / `podman` (dépend de 1).

## Limites acceptées

- Un fichier affiché contenant `133;C` peut couper en deux le bloc qui l'affiche. La fin
  de la commande externe referme tout.
- Une sortie écrite par un `preexec` de l'utilisateur avant la marque d'un thème ouvrirait
  une imbrication à tort.
- Rejeu commençant au milieu d'une imbrication : les marques sont lues comme celles d'un
  shell sans intégration jusqu'au premier signal privé.
- tmux ne transmet pas ces marques : rien à faire ici.

## Documentation

- `command-blocks.md` (cinq langues) : blocs réduits, nushell (rien à configurer, ses
  marques sont actives par défaut), exemple bash et zsh pour un conteneur ou `sudo -i`.
- README : liste des fonctionnalités, et tableau comparatif si vérifié.
- `docs/dev/architecture/command-blocks.md`, `modules.md`, et `decisions.md`
  (« One terminal per block » à nuancer).

## Vérification

Tests unitaires : scanner, table des règles, imbrication, rejeu, hôte OSC 7, réglage.
Essais manuels à faire, non vérifiés à ce stade : position du `C` de nushell après la
ligne tapée, fish 4 et powerlevel10k intégrés, `docker exec` et `sudo -i`.

## Découpage en tâches d'implémentation

1. [#673](https://github.com/marmotz/graphene-term/issues/673) : blocs depuis les marques OSC 133 sans intégration, et réglage.
2. [#674](https://github.com/marmotz/graphene-term/issues/674) : découpage des shells lancés dans un shell intégré (dépend de #673).
3. [#676](https://github.com/marmotz/graphene-term/issues/676) : dossier courant par OSC 7 (dépend de #674).
