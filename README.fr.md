# Graphene Term

Un émulateur de terminal moderne, accéléré par le GPU, pour Linux et macOS, écrit en
Rust, avec des blocs de commande, une invite utilisable à la souris, des onglets et des
panneaux.

[Site web](https://graphene.marmotz.dev/fr/) · [English](README.md)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="site/src/assets/screenshots/en/overview-dark.png">
  <img alt="Graphene Term" src="site/src/assets/screenshots/en/overview-light.png">
</picture>

- [Fonctionnalités](#fonctionnalités)
- [Comparatif](#comparatif)
- [Installation](#installation)
- [Configuration](#configuration)
- [Compiler depuis les sources](#compiler-depuis-les-sources)
- [Contribuer](#contribuer)
- [Documentation](#documentation)
- [Licence](#licence)

## Fonctionnalités

- **Rendu GPU** en truecolor, avec un fond translucide :
  [thèmes](docs/fr/themes.md#fond-translucide).
- **Blocs de commande** : chaque commande et sa sortie forment un bloc avec son code de
  retour, et une ligne d'en-tête avec son heure de lancement, sa durée et ce code ; sélectionnez-en un ou
  plusieurs avec leurs cases à cocher, des clics ou le menu du clic droit, copiez-les ou exportez-les depuis la barre
  de sélection, repliez-les et dépliez-les, ou utilisez les boutons du bloc survolé
  pour relancer sa commande (dans son propre répertoire si vous en avez changé), la copier ou copier sa sortie et ouvrir son menu ; relancez un bloc à chaque changement de fichier, chaque exécution remplaçant la précédente, en respectant `.gitignore` ; un bloc en échec a aussi une
  bande en tirets, reconnaissable sans les couleurs :
  [blocs de commande](docs/fr/command-blocks.md).
- **Erreurs expliquées** : sous une commande introuvable, refusée, à laquelle il manque un
  fichier, dont le port est pris ou le disque plein, une phrase dit ce qui s'est passé,
  sans IA, avec une commande pour comprendre qu'un bouton insère à l'invite ou exécute :
  [commandes en échec](docs/fr/command-blocks.md#commandes-en-échec).
- **Historique des blocs** (désactivé par défaut) : les commandes terminées et leur sortie
  sont gardées dans une base chiffrée, dont la clé est dans le trousseau du système, avec
  des limites d'âge et de taille, les secrets reconnus masqués, des commandes et des dossiers
  écartés, les hôtes distants ajoutés un par un, des panneaux et onglets privés qui
  n'enregistrent rien, la commande en cours à la fermeture d'un panneau gardée comme
  interrompue, les commandes terminées sans fenêtre ouverte enregistrées à sa reprise, et une fenêtre pour
  les retrouver des semaines plus tard (texte, échecs, dossier, hôte, période) avec un aperçu
  de leur sortie, pour les copier, les réinsérer, les exporter ou les effacer :
  [historique des blocs](docs/fr/command-blocks.md#historique-des-blocs).
- **Signets sur des blocs** : marquez un bloc par son icône ou `Ctrl+Shift+M`, allez d'un
  bloc marqué à l'autre, nommez-les, listez-les (`Ctrl+Alt+B`) et gardez-les quand
  l'historique est plein :
  [signets](docs/fr/command-blocks.md#signets).
- **Vue structurée** : affichez les sorties JSON, YAML, TOML, CSV ou alignées en colonnes
  en arbre ou en tableau dans leur bloc, pendant même la commande pour les formats lus ligne à ligne, par une étiquette ou `Ctrl+Shift+J`, puis repliez, triez et filtrez, et copiez ou exportez par le menu du clic droit :
  [vue structurée](docs/fr/command-blocks.md#vue-structurée).
- **Filtre de sortie** : affinez la sortie d'une commande sans la relancer, même pendant
  qu'elle s'exécute, par des étapes texte ou regex enchaînées, qui gardent ou excluent des lignes avec leur contexte,
  et des étapes jq sur du JSON ou JSON Lines, sans installer `jq` (`Ctrl+Shift+L`), puis copiez le résultat ou la commande shell équivalente :
  [filtrer une sortie](docs/fr/command-blocks.md#filtrer-une-sortie).
- **Export de blocs** : copiez les blocs sélectionnés en Markdown, en HTML en couleurs, en
  texte ANSI ou en image PNG, ou enregistrez-les dans un fichier, depuis une fenêtre avec
  aperçu (`Ctrl+Shift+Alt+S`) qui masque les secrets qu'elle reconnaît (avec des règles que vous pouvez modifier et compléter) et, sur demande, votre
  nom d'utilisateur, votre machine et votre dossier personnel, et vous laisse les rétablir ou en
  masquer d'autres :
  [exporter des blocs](docs/fr/command-blocks.md#exporter-des-blocs).
- **Comparaison de blocs** : sélectionnez deux blocs, ou comparez-en un à l'exécution
  précédente de sa commande (d'une session passée aussi, avec l'historique des blocs) ou à un bloc marqué, et lisez leurs sorties dans un onglet à part, unifiée ou côte à côte, avec les caractères modifiés surlignés, les lignes
  identiques repliées, `n` / `p` pour passer d'un écart à l'autre, à la demande les dates,
  durées et identifiants ignorés, et le résultat copié en diff unifié :
  [comparer des blocs](docs/fr/command-blocks.md#comparer-des-blocs).
- **Recherche dans l'historique** avec `Ctrl+Shift+F` : toutes les occurrences
  surlignées, bascules casse, regex et mot entier, filtres commande / sortie et code de
  retour : [recherche dans l'historique](docs/fr/command-blocks.md#rechercher-dans-lhistorique).
- **Triggers sur la sortie** : colorer les correspondances de vos propres motifs, ou leur
  ligne entière, dans la sortie des commandes, ou être notifié ou poser un signet sur le bloc à la première, avec des
  motifs fournis pour les erreurs, les avertissements, les fins de compilation et les
  demandes de mot de passe ; les vôtres s'écrivent dans les paramètres avec un aperçu en direct, ou se créent depuis le texte sélectionné :
  [triggers](docs/fr/triggers.md).
- **Intégration shell automatique** pour zsh, bash et fish, sans modifier vos fichiers
  de configuration : [intégration shell](docs/fr/command-blocks.md#intégration-shell). Un `bash`,
  `zsh` ou `fish` que vous y tapez la garde :
  [shells tapés dans un shell intégré](docs/fr/command-blocks.md#shells-tapés-dans-un-shell-intégré),
  et `sudo -i`, `su -` et `docker exec -it` aussi :
  [shells ouverts avec sudo](docs/fr/command-blocks.md#shells-ouverts-avec-sudo),
  [avec su](docs/fr/command-blocks.md#shells-ouverts-avec-su),
  [dans un conteneur](docs/fr/command-blocks.md#shells-ouverts-dans-un-conteneur).
- **Blocs dans les autres shells** : nushell et tout shell qui envoie les marques standard
  OSC 133 ont aussi des blocs, avec leur statut et leur durée, aussi dans `kubectl exec` :
  [shells sans l'intégration](docs/fr/command-blocks.md#shells-sans-lintégration).
  Le [répertoire courant](docs/fr/command-blocks.md#répertoire-courant) qu'ils envoient avec
  OSC 7 sert aux titres, aux nouveaux onglets et aux chemins.
- **Sessions SSH** : joignez un hôte avec `ssh` et gardez-y les blocs de commande et
  l'éditeur d'invite, sans rien y installer :
  [sessions SSH](docs/fr/command-blocks.md#sessions-ssh).
- **Hôtes SSH dans la palette de commandes** : les hôtes de `~/.ssh/config`, ou une
  destination saisie, ouverts dans un nouvel onglet ou un panneau divisé :
  [hôtes dans la palette de commandes](docs/fr/command-blocks.md#hôtes-dans-la-palette-de-commandes).
- **Reconnexion SSH** : quand une connexion échoue ou est coupée, relancez sa commande `ssh` avec
  un bouton sur le bloc, la palette de commandes ou un raccourci :
  [reconnexion](docs/fr/command-blocks.md#reconnexion).
- **Éditeur d'invite enrichi** : cliquez pour déplacer le curseur, sélectionnez à la
  souris ou avec `Shift+Flèche`, raccourcis d'éditeur :
  [éditeur de saisie](docs/fr/input-editor.md).
- **Méthodes de saisie (IME)** : texte chinois, japonais et coréen, emoji et caractères
  composés, composés au curseur et dans la palette de commandes :
  [méthodes de saisie](docs/fr/input-editor.md#méthodes-de-saisie-ime).
- **Confirmation des collages** : un texte avec un saut de ligne, collé dans un programme
  qui exécuterait chaque ligne aussitôt, est d'abord montré et attend votre accord :
  [coller plusieurs lignes](docs/fr/selection-and-clipboard.md#coller-plusieurs-lignes).
- **Contrôle du presse-papiers** : un programme ne copie du texte (OSC 52) que depuis le
  panneau actif de la fenêtre qui a le focus, chaque copie est signalée, et un réglage
  permet de demander ou de refuser :
  [les programmes qui copient du texte](docs/fr/selection-and-clipboard.md#les-programmes-qui-copient-du-texte).
- **Glisser-déposer** : un fichier ou un dossier déposé sur le terminal insère son chemin,
  protégé pour le shell :
  [déposer des fichiers](docs/fr/selection-and-clipboard.md#déposer-des-fichiers).
- **Onglets et panneaux**, déplacement des panneaux à la souris, zoom sur un panneau,
  saisie dans plusieurs panneaux à la fois : [onglets et panneaux](docs/fr/tabs-and-panes.md),
  [diffusion](docs/fr/tabs-and-panes.md#diffusion).
- **Couleurs des onglets** : donnez à un onglet une couleur du thème, ou n'importe quel
  `#rrggbb`, pour le retrouver d'un coup d'œil :
  [couleurs des onglets](docs/fr/tabs-and-panes.md#couleurs-des-onglets). Un profil peut la fixer
  pour le panneau actif : [couleur d'onglet d'un profil](docs/fr/profiles-and-layouts.md#couleur-donglet-dun-profil).
- **Icônes des onglets** : chaque onglet affiche une icône du programme de son panneau actif
  (shell, éditeur, `ssh`, conteneurs, `git`...), ou celle que vous lui choisissez :
  [icônes des onglets](docs/fr/tabs-and-panes.md#icônes-des-onglets).
- **Groupes d'onglets** : nommez et colorez des groupes d'onglets, repliez-les,
  glissez-les ou leurs onglets le long de la barre :
  [groupes d'onglets](docs/fr/tabs-and-panes.md#groupes-donglets).
- **Nouvelle fenêtre** par un raccourci ou la palette de commandes, dans le dossier du panneau
  actif : [fenêtres](docs/fr/tabs-and-panes.md#fenêtres).
- **Déplacer un onglet vers une autre fenêtre**, ou vers une nouvelle, depuis son menu ou la palette
  de commandes, ou faites-le glisser hors de la fenêtre, ses programmes continuant de tourner :
  [fenêtres](docs/fr/tabs-and-panes.md#fenêtres).
- **Plein écran** par `F11` (`Ctrl+Cmd+F` sur macOS) ou la palette de commandes :
  [fenêtres](docs/fr/tabs-and-panes.md#fenêtres).
- **Mode présentation** depuis la palette de commandes ou le menu du clic droit, qui agrandit
  le texte des panneaux d'une fenêtre pour la montrer, affiche les raccourcis et touches
  spéciales pressés (jamais le texte tapé), coupe ses notifications et masque à l'écran les
  secrets qu'il reconnaît (pas tous les secrets) :
  [mode présentation](docs/fr/tabs-and-panes.md#mode-présentation).
- **Rouvrir les onglets et panneaux fermés** par `Ctrl+Alt+U` (`Cmd+Shift+T` sur macOS),
  disposition, dossiers et nom compris, avec des shells neufs, et leur sortie précédente
  quand l'historique des blocs est activé :
  [réouverture](docs/fr/tabs-and-panes.md#rouvrir-les-onglets-et-panneaux-fermés).
- **Profils** : des jeux nommés (commande, répertoire, environnement, thème, couleurs, police, couleur d'onglet) pour un panneau,
  avec un profil par défaut : [profils](docs/fr/profiles-and-layouts.md). Eux et leurs règles se
  [modifient dans les réglages](docs/fr/profiles-and-layouts.md#modifier-dans-les-réglages).
- **Changement de profil automatique** : un panneau change de couleurs, de police et de couleur d'onglet selon des règles sur
  l'utilisateur, l'hôte ssh (alias ou `HostName`), le répertoire ou la commande :
  [changement automatique](docs/fr/profiles-and-layouts.md#changement-automatique).
- **Layouts** : onglets avec leurs couleurs, icônes et groupes, splits et ce que lance chaque panneau, décrits dans un fichier ou capturés depuis la fenêtre :
  [layouts](docs/fr/profiles-and-layouts.md#fichiers-de-layout). Modifiez-les
  [dans les réglages](docs/fr/profiles-and-layouts.md#modifier-les-layouts-dans-les-réglages), sur un aperçu à l'échelle.
- **Profils et layouts à portée de main** : un menu à côté du `+`, des entrées dans la palette et vos
  propres raccourcis : [raccourcis, palette et menu](docs/fr/profiles-and-layouts.md#raccourcis-palette-et-menu).
- **Ce qui s'ouvre au lancement** : une fenêtre vide, la dernière session, un layout par défaut ou une liste qui demande, et
  `graphene --layout <nom>` : [ouverture au lancement](docs/fr/profiles-and-layouts.md#ouverture-au-lancement).
- **Restauration de session** : onglets, disposition des panneaux, répertoires et tailles
  de police reviennent au lancement suivant : [configuration](docs/fr/configuration.md#window).
- **Des programmes qui survivent à la fenêtre** : ils tournent dans un processus
  d'arrière-plan. Que la fenêtre soit fermée en les gardant ou qu'elle plante, le
  lancement suivant la rouvre avec ses écrans, son historique et ses blocs de
  commande, même après une mise à jour. Une icône de la zone de notification (la barre
  des menus sous macOS) les rouvre ou les arrête :
  [onglets et panneaux](docs/fr/tabs-and-panes.md#fermeture-et-confirmation).
- **Sessions tmux** : lancez `tmux -CC` et les fenêtres et panes de la session deviennent des
  onglets et des panneaux de Graphene, avec leur historique, même à travers `ssh`. Divisez-les,
  déplacez-les, redimensionnez-les, renommez-les et fermez-les comme les autres ; ils
  reviennent d'eux-mêmes après un plantage ou une mise à jour :
  [sessions tmux](docs/fr/tmux.md).
- **Pilotage** : depuis la ligne de commande ou un script, `graphene ctl` liste les
  fenêtres, onglets et panneaux avec leurs répertoires et leurs commandes en cours, ouvre
  des fenêtres et des onglets, avec un profil ou tout un layout, divise, ferme les panneaux ou leur donne le focus, y tape
  du texte ou des touches, lit leur écran, leur historique ou leurs blocs de commande,
  même dans les fenêtres gardées en arrière-plan, affiche et masque le quick terminal, et
  signale ce qui se passe en direct (commande terminée, panneau fermé, focus déplacé),
  avec une sortie JSON : [pilotage](docs/fr/remote-control.md).
- **Taille de police par panneau**, avec `Ctrl+=` / `Ctrl+-` ou `Ctrl` + molette
  (`Cmd` sous macOS) :
  [raccourcis clavier](docs/fr/keybindings.md#défilement-et-taille-de-police).
- **Ligatures** et fonctionnalités OpenType des polices :
  [paramètres de police](docs/fr/configuration.md#font).
- **Interligne et espacement des caractères**, à régler selon sa vue, son écran et sa
  police, aussi par profil : [paramètres de police](docs/fr/configuration.md#font).
- **Polices de secours** de votre choix, dans l'ordre, pour les symboles, icônes ou
  écritures absents de votre police, aussi par profil :
  [paramètres de police](docs/fr/configuration.md#font).
- **Polices du gras et de l'italique** : une famille et un style pour le gras, l'italique et
  le gras italique, aussi par profil : [paramètres de police](docs/fr/configuration.md#font).
- **Cadres et séparateurs Powerline jointifs** : les caractères de cadre, de bloc et
  Powerline sont tracés par le terminal, sans raccord visible quels que soient la police et
  l'interligne : [paramètres de police](docs/fr/configuration.md#font).
- **Palette de commandes** avec recherche approximative sur toutes les actions, rangées
  en groupes titrés avec leurs icônes et vos actions récentes en tête, ce que fait celle
  sélectionnée, et `F1` pour ouvrir son aide :
  [palette de commandes](docs/fr/tabs-and-panes.md#palette-de-commandes).
- **Snippets** : des commandes enregistrées dans des fichiers TOML, globaux ou rangés
  dans un projet, listées dans la palette de commandes et insérées au prompt avec
  `Ctrl+Shift+S`, avec une popup pour remplir leurs paramètres `{{nom}}` dans la commande elle-même, et créés, rangés par catégories et modifiés dans l'fenêtre
  des paramètres ; un snippet contenant des caractères cachés n'est pas inséré :
  [snippets](docs/fr/snippets.md).
- **Assistant IA** (facultatif, désactivé par défaut) : posez une question dans un panneau à
  côté du terminal (`Ctrl+Shift+A`), avec Claude Code, Codex, Ollama ou une API OpenAI ou
  Anthropic (ses modèles chargés depuis le serveur, celui interrogé choisi dans le panneau), avec des en-têtes HTTP en plus quand un service les demande, les secrets dans le
  trousseau du système. Ce qui part vers un fournisseur distant est montré avant, secrets masqués, et
  l'assistant n'exécute rien. À votre clic, une commande proposée est insérée à l’invite, ou
  exécutée en conservant ce que vous aviez saisi (jamais une commande contenant des caractères cachés,
  affichée avec ces caractères écrits en clair), et une commande en échec peut être expliquée ou corrigée depuis son bloc :
  Des captures d'écran peuvent être collées ou déposées dans une question, pour les modèles
  qui acceptent les images : [assistant](docs/fr/assistant.md).
- **Guide d'utilisation intégré** : cette documentation dans un panneau à droite de la
  fenêtre, hors ligne et avec recherche, clair ou sombre, en anglais, français, espagnol, allemand ou
  italien, ouvert avec `Ctrl+Shift+F1`, avec un aide-mémoire des raccourcis en usage
  (`Ctrl+Shift+?`) : [panneau d'aide](docs/fr/getting-started.md#le-panneau-daide),
  [aide-mémoire](docs/fr/keybindings.md#aide-mémoire), et une courte
  [page d'accueil](docs/fr/welcome.md) des fonctions clés.
- **Premiers pas** : au premier lancement, une fenêtre propose de choisir le thème et la
  police, les astuces et l'assistant, facultatif, montre les touches à connaître, telles
  qu'elles sont réglées sur votre machine, et renvoie vers l'aide
  ([premiers pas](docs/fr/getting-started.md#la-fenêtre-des-premiers-pas)) ; puis une
  [astuce](docs/fr/getting-started.md#astuces) s'affiche une fois quand une fonction
  devient utile.
- **Journal des versions** : après une mise à jour, un résumé des changements depuis la
  dernière version lancée s'ouvre dans le panneau d'aide, groupé par type avec une icône et une
  couleur, les changements incompatibles sur un bandeau, dans la langue de l'interface ;
  tout l'historique et le détail sur GitHub sont à un clic :
  [journal des versions](docs/fr/getting-started.md#le-journal-des-versions).
- **Images dans le terminal** (protocole graphique de kitty avec animations, sixel) et **liens cliquables** (OSC 8 et
  URL détectées), un schéma inhabituel demandant avant de s'ouvrir :
  [images et liens](docs/fr/images-and-links.md#liens-cliquables).
- **Chemins de fichiers cliquables** : `src/main.rs:12:5` dans la sortie d'un compilateur ou
  de `grep -n` s'ouvre à sa ligne dans votre éditeur, dans un panneau divisé pour un
  éditeur de terminal, avec vos règles par extension :
  [chemins de fichiers](docs/fr/images-and-links.md#chemins-de-fichiers).
- **Hints** : `Ctrl+Shift+Space` étiquette les URL, chemins de fichiers, identifiants, nombres et vos propres
  motifs à l'écran, pour en copier, ouvrir ou insérer un ou plusieurs au clavier (jamais un
  texte contenant des caractères cachés) :
  [hints](docs/fr/hints.md).
- **Mode copie** : `Ctrl+Shift+Y` déplace un curseur dans la sortie au clavier, sur un
  écran figé pendant que la commande continue, pour sélectionner des caractères, des lignes
  ou un rectangle et les copier sans la souris, en sautant de commande en commande, en les
  repliant et en cherchant dans l'historique pour atteindre un résultat :
  [mode copie](docs/fr/selection-and-clipboard.md#mode-copie).
- **Sélection à la souris**, y compris rectangulaire, et transmission de la souris aux
  applications : [sélection et presse-papiers](docs/fr/selection-and-clipboard.md).
- **Raccourcis reconfigurables**, avec des raccourcis `Cmd` par défaut sous macOS,
  affichés avec les symboles des touches Mac (les
  raccourcis et gestes à la souris écrits `Ctrl` dans ce fichier sont ceux de Linux) :
  [raccourcis clavier](docs/fr/keybindings.md), [sous macOS](docs/fr/keybindings.md#raccourcis-macos).
- **Séquences de touches et modes** (`Ctrl+A V`, un mode de redimensionnement, les
  vôtres), réglés dans `keybindings.toml` ou dans les paramètres : [séquences](docs/fr/keybindings.md#séquences-de-touches) et
  [modes](docs/fr/keybindings.md#modes).
- **Protocole clavier de kitty** et modifyOtherKeys d'xterm pour les programmes qui les
  demandent (Neovim, Helix, fish 4, Vim), raccourcis de Graphene conservés :
  [protocoles clavier](docs/fr/keybindings.md#protocoles-clavier).
- **Notifications de bureau** pour les commandes longues, les programmes (OSC 9, OSC 777)
  et la cloche, et un **indicateur de progression** (OSC 9;4), dont les erreurs et les
  pauses se reconnaissent sans les couleurs :
  [notifications](docs/fr/configuration.md#notifications),
  [progression](docs/fr/tabs-and-panes.md#progression).
- **Quick terminal** attaché à un bord de l'écran, à activer (`enabled`), affiché et
  masqué par `graphene --quick-toggle` (macOS, X11, et Wayland par XWayland), démarré et restauré
  avec la session, avec un raccourci global facultatif (par le portail XDG du bureau sous
  Wayland),
  quitté par `graphene --quick-quit` :
  [quick terminal](docs/fr/quick-terminal.md).
- **Fenêtre des paramètres** indépendante, à placer à côté du terminal ou sur un autre
  écran pour voir chaque changement en direct, avec un champ de recherche, chaque paramètre expliqué avec un
  lien vers son aide, les paramètres modifiés marqués, filtrés et rétablis un par un ou par section, rechargement à chaud de la configuration, paramètres inconnus supprimés en un clic,
  taille de fenêtre mémorisée, notification de
  mise à jour, redémarrage sur la version qui vient d'être installée en gardant onglets
  et programmes, ou à la demande avec `graphene --restart` ou la palette de commandes :
  [configuration](docs/fr/configuration.md).
- **Vingt thèmes intégrés**, dont deux à fort contraste, vos propres fichiers de thème, un
  éditeur de thème, et des thèmes qui suivent le mode clair/sombre du système, avec ceux à fort contraste
  quand le système demande plus de contraste : [thèmes](docs/fr/themes.md).
- **Import de thèmes** : **Importer un thème…** dans l'éditeur de thème, avec aperçu en
  direct, ou `graphene --import-theme <fichier>`, reprend les couleurs d'un fichier de
  thème iTerm2, Kitty, Alacritty ou Ghostty :
  [importer un thème](docs/fr/themes.md#importer-un-thème).
- **Contraste minimal** (à activer) : un texte trop peu lisible sur son fond est corrigé
  à l'affichage, à 4,5:1 ou 7:1 : [thèmes](docs/fr/themes.md#contraste-minimal).
- **Curseur animé** (à activer) : un glissement
  lissé ou un clignotement en fondu, coupés quand la fenêtre n'a pas le focus. Vous
  pouvez aussi écrire votre propre effet de
  curseur en shader WGSL, rechargé à l'enregistrement : [effets visuels](docs/fr/effects.md).
- **Effet de fenêtre** (sur option) : l'aspect d'un ancien écran cathodique, ou votre
  propre shader WGSL lisant ce qui est dessiné, sur le terminal, l'interface ou toute la
  fenêtre : [effets visuels](docs/fr/effects.md#effet-de-fenêtre).
- **Interface en anglais et en français**, avec leurs variantes britannique et
  canadienne, et en espagnol, allemand et italien, selon la langue et la région du
  système, nombres, erreurs de configuration et listes des paramètres compris :
  [paramètre de langue](docs/fr/configuration.md#général).

## Comparatif

Graphene comparé à d'autres terminaux Linux, chacun dans sa configuration par défaut.

✅ pris en charge, ❌ non pris en charge, ⚠️ partiel (voir les notes sous le tableau).

| Fonctionnalité                                                                              | Graphene | Alacritty 0.17.0 | Kitty 0.51.1 | Ghostty 1.4.0 | WezTerm nightly 20261223 | Terminator 2.1.6 | GNOME Terminal 3.60.0 |
|---------------------------------------------------------------------------------------------|----------|------------------|--------------|---------------|--------------------------|------------------|-----------------------|
| **Rendu**                                                                                   |          |                  |              |               |                          |                  |                       |
| Rendu GPU                                                                                   | ✅        | ✅                | ✅            | ✅             | ✅                        | ❌                | ❌                     |
| Truecolor                                                                                   | ✅        | ✅                | ✅            | ✅             | ✅                        | ✅                | ✅                     |
| Images dans le terminal (protocole graphique de kitty, avec animations)                     | ✅        | ❌                | ✅            | ✅             | ⚠️¹                      | ❌                | ❌                     |
| Images sixel                                                                                | ✅        | ❌                | ❌            | ❌             | ✅                        | ✅                | ⚠️²                   |
| Fond transparent                                                                            | ✅        | ✅                | ✅            | ✅             | ✅                        | ✅                | ❌                     |
| Vos propres shaders                                                                         | ✅        | ❌                | ✅            | ✅             | ❌                        | ❌                | ❌                     |
| **Shell**                                                                                   |          |                  |              |               |                          |                  |                       |
| Blocs de commande avec code de retour                                                       | ✅        | ❌                | ❌            | ❌             | ❌                        | ❌                | ❌                     |
| Replier / déplier les sorties                                                               | ✅        | ❌                | ❌            | ❌             | ❌                        | ❌                | ❌                     |
| Signets sur les blocs de commande, gardés quand l'historique est plein                      | ✅        | ❌                | ❌            | ❌             | ❌                        | ❌                | ❌                     |
| Surligner la sortie selon vos propres motifs                                                | ✅        | ❌                | ⚠️²⁰         | ❌             | ❌                        | ❌                | ❌                     |
| Copier une commande ou sa sortie                                                            | ✅        | ❌                | ⚠️³          | ⚠️²³          | ⚠️⁴                      | ❌                | ❌                     |
| Exporter une commande et sa sortie (Markdown, HTML, ANSI, image)                            | ✅        | ❌                | ⚠️¹⁷         | ⚠️²³          | ❌                        | ❌                | ⚠️¹⁸                  |
| Vue structurée de la sortie d'un bloc (JSON, YAML, TOML, CSV, tableaux)                     | ✅        | ❌                | ❌            | ❌             | ❌                        | ❌                | ❌                     |
| Filtrer la sortie d'une commande sans la relancer                                           | ✅        | ❌                | ⚠️²⁷         | ❌             | ❌                        | ❌                | ❌                     |
| Intégration shell automatique (zsh, bash, fish) sans modifier les fichiers de configuration | ✅        | ❌                | ✅            | ✅             | ⚠️²⁵                     | ❌                | ❌                     |
| Intégration shell via SSH, rien à installer sur l'hôte                                      | ✅        | ❌                | ⚠️¹¹         | ❌             | ❌                        | ❌                | ❌                     |
| Éditeur d'invite enrichi (curseur à la souris, sélection, raccourcis d'éditeur)             | ✅        | ❌                | ⚠️⁵          | ⚠️⁵           | ❌                        | ❌                | ❌                     |
| **Disposition**                                                                             |          |                  |              |               |                          |                  |                       |
| Onglets                                                                                     | ✅        | ❌                | ✅            | ✅             | ✅                        | ✅                | ✅                     |
| Panneaux                                                                                    | ✅        | ❌                | ✅            | ✅             | ✅                        | ✅                | ❌                     |
| Déplacer les panneaux à la souris                                                           | ✅        | ❌                | ✅            | ✅             | ❌                        | ✅                | ❌                     |
| Zoom sur un panneau                                                                         | ✅        | ❌                | ✅            | ✅             | ✅                        | ✅                | ❌                     |
| Profils (commande, répertoire, couleurs, police par panneau)                                | ✅        | ❌                | ⚠️¹²         | ❌             | ⚠️¹³                     | ✅                | ⚠️¹⁴                  |
| Layouts enregistrés (onglets, splits, ce que lance chaque panneau)                          | ✅        | ❌                | ✅            | ❌             | ⚠️¹⁵                     | ✅                | ❌                     |
| Changement de profil automatique par règles                                                 | ✅        | ❌                | ❌            | ❌             | ⚠️¹⁶                     | ❌                | ❌                     |
| Palette de commandes (recherche approximative)                                              | ✅        | ❌                | ✅            | ⚠️²⁴          | ✅                        | ❌                | ❌                     |
| Programmes qui survivent à la fermeture ou au plantage de la fenêtre                        | ✅        | ❌                | ❌            | ❌             | ⚠️¹⁰                     | ❌                | ❌                     |
| Lister les fenêtres, onglets et panneaux en ligne de commande                               | ✅        | ❌                | ⚠️²¹         | ❌             | ✅                        | ⚠️²²             | ❌                     |
| Écrire dans un panneau et lire son texte depuis la ligne de commande                        | ✅        | ❌                | ⚠️²¹         | ❌             | ✅                        | ❌                | ❌                     |
| Fenêtres tmux en onglets et panneaux (`tmux -CC`)                                           | ✅        | ❌                | ❌            | ❌             | ✅                        | ❌                | ❌                     |
| Assistant IA sur vos blocs de commande (facultatif)                                         | ✅        | ❌                | ❌            | ❌             | ❌                        | ❌                | ❌                     |
| **Interaction**                                                                             |          |                  |              |               |                          |                  |                       |
| Liens cliquables (OSC 8 et URL détectées)                                                   | ✅        | ✅                | ✅            | ✅             | ✅                        | ✅                | ✅                     |
| Hints au clavier : étiquettes sur les URL à l'écran pour les copier ou les ouvrir           | ✅        | ✅                | ✅            | ❌             | ✅                        | ❌                | ❌                     |
| Ouvrir d'un clic un chemin de fichier à sa ligne dans l'éditeur                             | ✅        | ❌                | ⚠️¹⁹         | ❌             | ❌                        | ❌                | ❌                     |
| Sélectionner et copier n'importe quel texte au clavier                                     | ✅        | ✅                | ❌            | ⚠️²⁶           | ✅                        | ❌                | ❌                     |
| Sélection rectangulaire                                                                     | ✅        | ✅                | ✅            | ✅             | ✅                        | ✅                | ✅                     |
| Transmission de la souris aux applications                                                  | ✅        | ✅                | ✅            | ✅             | ✅                        | ✅                | ✅                     |
| Raccourcis clavier modifiables                                                              | ✅        | ✅                | ✅            | ✅             | ✅                        | ✅                | ✅                     |
| Séquences de touches et raccourcis modaux                                                   | ✅        | ❌                | ✅            | ✅             | ✅                        | ❌                | ❌                     |
| **Configuration**                                                                           |          |                  |              |               |                          |                  |                       |
| Fenêtre des paramètres (interface graphique)                                                | ✅        | ❌                | ❌            | ❌             | ❌                        | ✅                | ✅                     |
| Rechargement à chaud de la configuration                                                    | ✅        | ✅                | ✅            | ⚠️⁶           | ✅                        | ✅                | ✅                     |
| Thèmes qui suivent le mode clair/sombre du système                                          | ✅        | ❌                | ✅            | ✅             | ⚠️⁷                      | ❌                | ⚠️⁸                   |
| Thèmes intégrés                                                                             | ✅        | ❌                | ✅            | ✅             | ✅                        | ✅                | ✅                     |
| Interface traduite (en, fr, es, de, it)                                                     | ✅        | ❌                | ❌            | ✅             | ❌                        | ✅                | ✅                     |
| Taille de fenêtre mémorisée                                                                 | ✅        | ❌                | ✅            | ❌             | ❌                        | ❌                | ❌                     |
| Notification de mise à jour                                                                 | ✅        | ❌                | ⚠️⁹          | ❌             | ✅                        | ❌                | ❌                     |

1. WezTerm implémente une partie du protocole graphique de kitty.
2. GNOME Terminal : désactivé par défaut, à activer dans les préférences du profil.
3. Kitty copie ou affiche la sortie de la dernière commande avec un raccourci, pas la
   commande.
4. WezTerm sélectionne une commande ou sa sortie une fois son intégration shell en place
   (voir la note 25).
5. Kitty et Ghostty déplacent le curseur au clic dans l'invite, sans sélection à la souris.
6. Ghostty recharge sa configuration avec un raccourci (`Ctrl+Shift+,`), pas tout seul.
7. WezTerm demande quelques lignes de Lua dans la configuration.
8. GNOME Terminal suit le mode du système uniquement avec les couleurs du thème système.
9. Kitty ne vérifie les mises à jour que dans ses versions officielles, pas dans les
   paquets des distributions.
10. WezTerm garde les programmes dans son serveur de multiplexage une fois un domaine
    unix configuré et utilisé pour s'y connecter.
11. Kitty : avec `kitten ssh` à la place de `ssh`.
12. Kitty n’a pas de profils nommés : chaque commande `launch` prend son répertoire,
    son environnement et ses couleurs.
13. Les entrées du menu de lancement de WezTerm fixent la commande, le répertoire et
    l’environnement, pas les couleurs ni la police.
14. GNOME Terminal : un profil par onglet ou fenêtre, sans panneaux.
15. WezTerm : à écrire en script Lua, sans enregistrement de la fenêtre courante.
16. WezTerm : à écrire en script Lua, qui change toute une fenêtre.
17. Kitty : la sortie de la dernière commande seulement, en texte ANSI, avec `kitten @ get-text`.
18. GNOME Terminal copie en HTML une sélection faite à la main.
19. Kitty : au clavier (`Ctrl+Shift+P`, puis `N`), pas au clic.
20. Kitty : avec les marques (*marks*), activées par un raccourci ou une commande.
21. Kitty : avec `kitten @`, une fois `allow_remote_control` activé.
22. Terminator : `remotinator` liste les identifiants des terminaux, puis donne l'onglet et
    la fenêtre d'un seul à la fois.
23. Ghostty : `Ctrl` + triple clic sélectionne la sortie d'une commande, sans la commande,
    pour la copier en texte, HTML ou ANSI.
24. Ghostty : la palette de commandes cherche le texte tel que saisi, sans recherche
    approximative.
25. WezTerm : certains paquets (Fedora, Debian, Arch) activent son intégration shell pour
    bash et zsh ; sinon il faut l'ajouter à vos fichiers de configuration.
26. Ghostty : le clavier ne fait qu'ajuster une sélection faite à la souris ou avec tout
    sélectionner.
27. Kitty : ouvre la sortie de la dernière commande dans un pager, comme `less`, qui peut
    filtrer ses lignes.

## Installation

Sous **Arch Linux**, installez `graphene-term-bin` depuis l'AUR
(`paru -S graphene-term-bin` ou `yay -S graphene-term-bin`). Sinon, téléchargez un paquet
depuis la [page des releases](https://github.com/marmotz/graphene-term/releases) :

Les paquets Linux existent pour les ordinateurs x86_64 et ARM64.

- **Debian, Ubuntu** : le dépôt apt signé (mises à jour avec le système), ou le `.deb`
- **Fedora, RHEL** : le dépôt dnf signé (mises à jour avec le système), ou le `.rpm`
- **openSUSE** : `.rpm`
- **Toute distribution Linux** : `.AppImage` ou `.tar.gz`
- **macOS** (Apple Silicon ou Intel) : `brew install --cask marmotz/tap/graphene-term` (mises à
  jour avec `brew upgrade`), `.dmg`, ou `.tar.gz` pour la ligne de commande

Les commandes d'installation, le premier lancement sur macOS et la désinstallation sont
dans le [guide d'installation](docs/fr/installation.md).

## Configuration

Les paramètres sont dans `~/.config/graphene/config.toml` sous Linux, ou
`~/Library/Application Support/graphene/config.toml` sous macOS. Le fichier est créé au
premier lancement avec tous les paramètres en commentaire, et les modifications
s'appliquent dès l'enregistrement. La fenêtre des paramètres (`Ctrl+,`) modifie le même
fichier.

Chaque paramètre est décrit dans le [guide de configuration](docs/fr/configuration.md).

## Compiler depuis les sources

Il faut Rust (stable, via [rustup](https://rustup.rs)), Git et un compilateur C, ainsi
que Perl et `make` sur Linux.

```bash
git clone https://github.com/marmotz/graphene-term.git
cd graphene-term
cargo build --release
```

Le programme est `target/release/graphene`. Les détails par système sont dans le
[guide d'installation](docs/fr/installation.md#compiler-depuis-les-sources) ; pour
travailler sur Graphene lui-même, voir [CONTRIBUTING.md](CONTRIBUTING.md) (en anglais).

## Contribuer

Les rapports de bug et les pull requests sont les bienvenus : lisez
[CONTRIBUTING.md](CONTRIBUTING.md) (en anglais).

## Documentation

- [Guide d'utilisation](docs/fr/README.md), aussi [in English](docs/en/README.md),
  [en español](docs/es/README.md), [auf Deutsch](docs/de/README.md) et
  [in italiano](docs/it/README.md) : installation, configuration, thèmes, raccourcis,
  onglets et panneaux, blocs de commande et plus encore.
- [Documentation contributeur](docs/dev/README.md) (en anglais) : vision, architecture,
  décisions techniques, guide de développement.

## Licence

Graphene Term est distribué sous la licence [MIT](LICENSE-MIT) ou
[Apache-2.0](LICENSE-APACHE), au choix.
