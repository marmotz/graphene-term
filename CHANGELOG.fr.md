# Changelog

_Ce fichier est généré depuis `changelog.toml` : ne le modifiez pas à la main._

## 0.10.0 - 2026-12-28

### Changements incompatibles

- Sous macOS, les raccourcis par défaut utilisent `Cmd` au lieu de `Ctrl`, et les touches `Ctrl` libérées vont au programme du terminal. Vos propres raccourcis restent appliqués : si vous préférez ceux avec `Ctrl`, remettez-les dans `keybindings.toml`, où `Cmd` peut être écrit à la place de `Super`.
- Sous macOS, les gestes à la souris utilisent `Cmd` au lieu de `Ctrl` (liens dans les programmes qui utilisent la souris, taille de police à la molette, clics de diffusion et de sélection de blocs), et `Option` + glisser sélectionne un rectangle.

### Nouveautés

- Intégration de tmux : avec `tmux -CC`, les fenêtres et les panes d'une session deviennent des onglets et des panneaux de Graphene, même à travers `ssh`, avec leur historique, les raccourcis habituels et la souris. Ils reviennent d'eux-mêmes après un plantage ou une mise à jour, et fermer la fenêtre quitte la session sans l'arrêter.
- Assistant IA facultatif, désactivé par défaut, dans un panneau à côté du terminal (`Ctrl+Shift+A`) : il montre ce qui est envoyé, les secrets masqués. Il peut expliquer ou corriger une commande depuis son bloc, exécuter ou insérer les commandes qu'il propose et lire des captures d'écran. Les fournisseurs et les clés se configurent dans les paramètres.
- Les blocs de commande ont une ligne d'en-tête avec l'heure de début, la durée (comptée tant que la commande s'exécute) et le code de sortie d'une commande en échec, ainsi que des boutons pour copier la commande ou sa sortie.
- Déplacez un onglet vers une nouvelle fenêtre ou une autre, en le faisant glisser hors de la sienne ou depuis son menu, sans arrêter ses programmes. Ouvrez de nouvelles fenêtres, rouvrez les onglets et panneaux fermés, et passez en plein écran avec `F11` (`Ctrl+Cmd+F` sous macOS), qui n'est plus transmis au programme du terminal.
- Le terminal rapide fonctionne sous Wayland. Son raccourci global fonctionne aussi depuis les applications Wayland, par l'intermédiaire du bureau, qui peut demander de le confirmer et utiliser une autre touche.
- De nouvelles façons d'installer et de mettre à jour : des dépôts apt et dnf signés, un cask Homebrew sous macOS et des paquets Linux pour ARM64. Les téléchargements peuvent être vérifiés (paquets `.rpm` signés, attestation de provenance).

### Changements

- Sous macOS, les raccourcis sont affichés avec les symboles des touches Mac, et les champs de texte comme la ligne de commande à l'invite utilisent les touches d'édition du système ; leurs touches `Ctrl` ne sont plus interceptées.
- Les paramètres inconnus sont listés dans les paramètres avec un bouton pour les supprimer, et leur bannière est désormais neutre.

### Sécurité

- Intégration SSH renforcée : chaque connexion a désormais son propre jeton, limité à cette connexion. Reconnectez les sessions SSH ouvertes avant la mise à jour.
- Le texte collé ne peut plus agir sur le shell comme une frappe au clavier : les caractères de contrôle, sauf les tabulations et les sauts de ligne, sont retirés. Coller plusieurs lignes dans un programme qui les exécuterait aussitôt demande désormais une confirmation, avec un aperçu.
- Les snippets, l'action Insérer des hints et l'assistant ne collent, n'insèrent et n'exécutent plus un texte contenant des caractères cachés (bidirectionnels ou invisibles), qui pourrait se lire autrement que ce qu'il fait. L'assistant masque aussi davantage de secrets avant l'envoi.
- Aucun chemin de fichier ni lien `file:` n'est cliquable dans la sortie d'une session distante ou d'une commande ssh intégrée. Un lien avec un schéma inhabituel affiche son adresse entière et demande avant de s'ouvrir ; une adresse sans schéma n'est jamais ouverte.
- Un programme ne peut copier dans le presse-papiers que depuis le panneau actif de la fenêtre qui a le focus, et une note le signale ; un paramètre permet aussi de demander à chaque fois ou de toujours refuser.
- Corrige une faille par laquelle un seul message reçu via D-Bus pouvait couper Graphene des services du bureau Linux.

### Correctifs

- Déposer un fichier ou un dossier sur le terminal insère son chemin, protégé pour le shell, sous Wayland aussi.
- Les programmes peuvent reconnaître Graphene et sa version, y compris à travers SSH (XTVERSION et `TERM_PROGRAM_VERSION`).
- La dernière sortie d'un programme qui se termine n'est plus perdue, un plantage avec certaines images animées est corrigé et, sous macOS, **Quit** demande confirmation quand un programme s'exécute encore.

<details>
<summary>Tous les changements</summary>

### Changements incompatibles

- Sous macOS, les raccourcis par défaut utilisent désormais `Cmd` au lieu de `Ctrl` (`Cmd+C`, `Cmd+V`, `Cmd+T`, `Cmd+W`...), et les touches `Ctrl` libérées vont au programme du terminal. Vos propres raccourcis restent appliqués : remettez ceux avec `Ctrl` dans `keybindings.toml` si vous les préférez. `Cmd` peut y être écrit à la place de `Super`. ([#694](https://github.com/marmotz/graphene-term/pull/694))
- Sous macOS, les gestes à la souris utilisent Cmd au lieu de Ctrl (lien dans un programme qui utilise la souris, taille de police à la molette, clics de diffusion et de sélection de blocs), et Option + glisser sélectionne un rectangle. ([#694](https://github.com/marmotz/graphene-term/pull/694))

### Nouveautés

- Ouvrez une session tmux avec `tmux -CC` : ses fenêtres et ses panes deviennent des onglets et des panneaux de Graphene, avec leur historique, même à travers `ssh`. ([#527](https://github.com/marmotz/graphene-term/pull/527))
- Divisez, fermez, déplacez, redimensionnez, zoomez et renommez les onglets et panneaux d'une session tmux depuis Graphene, avec les raccourcis habituels et la souris. Leur taille de police change pour toute la session. ([#527](https://github.com/marmotz/graphene-term/pull/527))
- Les onglets d'une session tmux reviennent d'eux-mêmes après un plantage, une mise à jour de Graphene ou une fenêtre gardée en arrière-plan. Fermer la fenêtre quitte la session, dont les programmes continuent. ([#527](https://github.com/marmotz/graphene-term/pull/527))
- Une commande proposée par l’assistant s’exécute en un clic ; ce que vous aviez saisi à l’invite revient ensuite. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Demandez à l'assistant d'expliquer ou de corriger une commande depuis son bloc : menu contextuel, palette de commandes et bouton sur les commandes en échec. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Joignez des captures d'écran à une question de l'assistant : collez-les ou déposez des fichiers PNG, pour les modèles qui acceptent les images ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Choisissez comment une API de l'assistant IA reçoit sa clé : Authorization: Bearer ou x-api-key. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Choisissez le modèle de l'assistant IA dans son panneau, parmi ceux que vous listez pour un fournisseur. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Configurez l'assistant IA dans les réglages : activez-le, ajoutez, modifiez ou supprimez des fournisseurs, enregistrez une clé d'API dans le trousseau du système et testez un fournisseur. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Chargez dans les réglages les modèles d’un fournisseur API de l’assistant, et choisissez-en un dans une liste filtrable. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Marquez comme secret un en-tête HTTP d’un fournisseur de l’assistant : sa valeur est gardée dans le trousseau du système et non dans le fichier de configuration. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Assistant IA facultatif : posez des questions à un modèle dans un panneau à côté du terminal (Ctrl+Shift+A), avec l'aperçu de ce qui est envoyé et les secrets masqués. Désactivé par défaut. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Envoyez vos propres en-têtes HTTP à un fournisseur API de l’assistant, avec {session_id} pour un identifiant de la conversation. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Les réponses de l'assistant sont mises en forme, et chaque commande proposée se copie, ou s'insère à l'invite sans être exécutée. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Quand des caractères de contrôle sont retirés d'un collage, un petit encart en bas à droite des panneaux le signale ; il se ferme au bout de 5 secondes ou d'un clic. ([#569](https://github.com/marmotz/graphene-term/pull/569))
- Debian et Ubuntu : un dépôt apt signé apporte les nouvelles versions de Graphene Term avec les mises à jour du système. ([#754](https://github.com/marmotz/graphene-term/pull/754))
- Fedora et RHEL : un dépôt dnf signé apporte les nouvelles versions de Graphene Term avec les mises à jour du système. ([#754](https://github.com/marmotz/graphene-term/pull/754))
- Paquets Linux pour les ordinateurs ARM64 : `.deb`, `.rpm`, AppImage et `.tar.gz`, en plus de ceux pour x86_64. ([#754](https://github.com/marmotz/graphene-term/pull/754))
- macOS : installez Graphene Term avec Homebrew (`brew install --cask marmotz/tap/graphene-term`) et recevez les nouvelles versions avec `brew upgrade`. ([#754](https://github.com/marmotz/graphene-term/pull/754))
- Le paquet AUR `graphene-term-bin` s’installe aussi sur les ordinateurs ARM64 (aarch64). ([#754](https://github.com/marmotz/graphene-term/pull/754))
- Les paquets `.rpm` sont signés avec la clé de dépôt de Graphene Term : `rpm --checksig` montre qu'un téléchargement est authentique. ([#754](https://github.com/marmotz/graphene-term/pull/754))
- Chaque bloc de commande a une ligne d'en-tête qui montre la durée de la commande et le code de retour d'une commande en échec. La section **Blocs** des réglages désactive chacun d'eux. ([#755](https://github.com/marmotz/graphene-term/pull/755))
- Le bloc survolé propose des boutons pour copier sa commande, copier sa sortie et ouvrir son menu. La section **Blocs** des réglages désactive chacun d'eux. ([#755](https://github.com/marmotz/graphene-term/pull/755))
- La ligne d'en-tête d'une commande en cours compte sa durée, à partir de 1 s. ([#755](https://github.com/marmotz/graphene-term/pull/755))
- La ligne d'en-tête d'un bloc de commande montre désormais l'heure de lancement de la commande, avec la date si ce n'est pas aujourd'hui. La section **Blocs** des réglages permet de la désactiver. ([#755](https://github.com/marmotz/graphene-term/pull/755))
- Faites glisser un onglet hors de la fenêtre pour le placer dans une nouvelle fenêtre : ses programmes continuent de tourner. ([#756](https://github.com/marmotz/graphene-term/pull/756))
- Déplacez un onglet vers une nouvelle fenêtre ou une autre fenêtre depuis son menu ou la palette de commandes : ses programmes continuent de tourner. ([#756](https://github.com/marmotz/graphene-term/pull/756))
- Ouvrez une nouvelle fenêtre avec `Ctrl+Shift+N` (`Cmd+N` sur macOS) ou la palette de commandes, dans le dossier du panneau actif. ([#756](https://github.com/marmotz/graphene-term/pull/756))
- Rouvre les derniers onglets et panneaux fermés par `Ctrl+Alt+U` (`Cmd+Shift+T` sur macOS) ou depuis la palette de commandes, avec leur disposition, leurs dossiers et leur nom, dans des shells neufs. ([#756](https://github.com/marmotz/graphene-term/pull/756))
- Bascule en plein écran par `F11` (`Ctrl+Cmd+F` sur macOS) ou depuis la palette de commandes. `F11` ne parvient plus au programme qui tourne dans le terminal. ([#756](https://github.com/marmotz/graphene-term/pull/756))
- Le quick terminal fonctionne désormais sous Wayland, par XWayland : `graphene --quick-toggle` l'affiche et le masque sans rien à configurer. ([#757](https://github.com/marmotz/graphene-term/pull/757))
- Sous Wayland, le raccourci global du quick terminal marche désormais aussi depuis les applications Wayland, par le bureau : il peut vous demander de le confirmer et utiliser une autre touche. ([#757](https://github.com/marmotz/graphene-term/pull/757))

### Changements

- L'onglet des paramètres liste les paramètres inconnus de tous les fichiers de configuration, de thème et de profil avec leur fichier, et chacun a un bouton **Supprimer**. ([#540](https://github.com/marmotz/graphene-term/pull/540))
- Quand les seuls problèmes de configuration sont des paramètres inconnus, le bandeau est désormais neutre, indique qu'ils sont ignorés, et propose **Voir** pour ouvrir les paramètres et **×** pour le masquer. ([#540](https://github.com/marmotz/graphene-term/pull/540))
- Le dialogue d’intégration SSH indique de quel hôte vient la demande quand ssh a été lancé depuis un hôte distant. ([#574](https://github.com/marmotz/graphene-term/pull/574))
- Sur macOS, les raccourcis s'affichent avec les symboles des touches Mac dans la palette de commandes, les menus, les réglages, l'aide des touches et l'aide-mémoire. ([#694](https://github.com/marmotz/graphene-term/pull/694))
- Sous macOS, les champs de texte et la ligne de commande à l’invite utilisent les touches d’édition du système : `Cmd+A`, `Cmd+Left` / `Right`, `Option+Left` / `Right` par mot, et dans les champs de texte `Cmd+C`, `Cmd+X`, `Cmd+V`. Leurs touches `Ctrl` ne sont plus interceptées. ([#694](https://github.com/marmotz/graphene-term/pull/694))
- Sous X11, un onglet glissé hors de sa fenêtre devient une fenêtre que le bureau déplace et ancre ; lâchez-la sur une barre d'onglets pour l'y déplacer ou annuler. ([#756](https://github.com/marmotz/graphene-term/pull/756))
- Dans le thème graphene-night, l'onglet affiché se détache davantage de la barre d'onglets. ([#759](https://github.com/marmotz/graphene-term/pull/759))
- Les barres de titre des panneaux sont plus fines et se détachent légèrement du fond du terminal : avec plusieurs panneaux, le panneau actif se repère à son cadre et à son titre plus contrasté. Les panneaux en diffusion gardent leur barre colorée. ([#759](https://github.com/marmotz/graphene-term/pull/759))

### Sécurité

- Les caractères de contrôle, sauf les tabulations et les sauts de ligne, sont retirés du texte collé, qui ne peut plus agir sur le shell comme une frappe au clavier. ([#569](https://github.com/marmotz/graphene-term/pull/569))
- Les snippets et l'action Insérer des hints ne collent plus un texte contenant des caractères cachés (bidirectionnels ou invisibles), qui pourrait se lire autrement que ce qu'il fait ; une bannière montre où ils sont. ([#572](https://github.com/marmotz/graphene-term/pull/572))
- L'assistant n'insère et n'exécute plus une commande contenant des caractères cachés (bidirectionnels ou invisibles), qui pourrait se lire autrement que ce qu'elle fait ; il les montre par leur code, comme U+202E. ([#572](https://github.com/marmotz/graphene-term/pull/572))
- L'assistant masque davantage de secrets avant l'envoi : les jetons Google, npm et Hugging Face, les valeurs des options comme `--password`, des noms comme `DB_PASS`, et le mot de passe donné à `curl -u`. ([#572](https://github.com/marmotz/graphene-term/pull/572))
- Renforce l’intégration SSH : chaque connexion a désormais son propre jeton, limité à cette connexion. Reconnectez les sessions SSH ouvertes avant la mise à jour. ([#574](https://github.com/marmotz/graphene-term/pull/574))
- Aucun chemin de fichier ni lien file: n’est cliquable dans la sortie d’une session distante, ni dans le bloc d’une commande ssh intégrée, même lancée par un alias. ([#574](https://github.com/marmotz/graphene-term/pull/574))
- Un lien défini par un programme avec un schéma inhabituel, comme `ssh:`, affiche désormais son adresse entière et demande avant de s'ouvrir. Une adresse sans schéma n'est jamais ouverte. ([#576](https://github.com/marmotz/graphene-term/pull/576))
- Coller un texte contenant un saut de ligne dans un programme qui exécuterait chaque ligne aussitôt demande désormais une confirmation, avec un aperçu. **Ne plus demander** la désactive, et **Confirmer les collages de plusieurs lignes** dans les paramètres la rétablit. ([#576](https://github.com/marmotz/graphene-term/pull/576))
- Un programme ne peut désormais copier du texte dans le presse-papiers que depuis le panneau actif de la fenêtre qui a le focus, et une note signale chaque copie ou refus. **Écritures du presse-papiers par les programmes**, dans les paramètres, permet aussi de demander à chaque fois ou de toujours refuser. ([#576](https://github.com/marmotz/graphene-term/pull/576))
- Corrige une faille par laquelle un seul message reçu via D-Bus pouvait couper Graphene des services du bureau Linux. ([#657](https://github.com/marmotz/graphene-term/pull/657))
- Une politique de sécurité explique comment signaler une faille en privé sur GitHub. Seule la dernière version reçoit les correctifs de sécurité. ([#750](https://github.com/marmotz/graphene-term/pull/750))
- Les fichiers des versions ont une attestation de provenance : `gh attestation verify` montre qu'un téléchargement a été construit par le workflow de publication du projet. ([#750](https://github.com/marmotz/graphene-term/pull/750))

### Correctifs

- L’erreur affichée quand `links.open`, `profiles.rules`, `hints.patterns` ou `trigger` n’est pas une liste de tables dit maintenant quoi écrire, par exemple `[[links.open]]`. ([#566](https://github.com/marmotz/graphene-term/pull/566))
- Graphene répond désormais à la requête XTVERSION avec son nom et sa version, pour que les programmes exécutés par SSH le reconnaissent. ([#567](https://github.com/marmotz/graphene-term/pull/567))
- Sous Linux, la fenêtre s’identifie désormais auprès du bureau : le dock peut afficher l’icône de Graphene et regrouper ses fenêtres. ([#567](https://github.com/marmotz/graphene-term/pull/567))
- Les programmes peuvent désormais lire la version de Graphene dans la variable d’environnement TERM_PROGRAM_VERSION, pour adapter leur comportement. ([#567](https://github.com/marmotz/graphene-term/pull/567))
- Déposer un fichier ou un dossier sur le terminal insère son chemin, protégé pour le shell, y compris sous Wayland, où l'assistant reçoit aussi les images déposées. ([#570](https://github.com/marmotz/graphene-term/pull/570))
- Une action choisie dans la palette de commandes ouverte depuis l'onglet Paramètres n'agit plus sur le terminal caché derrière : les paramètres sont d'abord quittés, pour voir ce qui se passe. ([#571](https://github.com/marmotz/graphene-term/pull/571))
- Les raccourcis d'onglets et la palette de commandes fonctionnent depuis l'onglet Paramètres, au lieu d'écrire dans son champ de recherche. ([#571](https://github.com/marmotz/graphene-term/pull/571))
- La dernière sortie d'un programme qui se termine n'est plus perdue. ([#573](https://github.com/marmotz/graphene-term/pull/573))
- Une fenêtre reprise conserve l’intégration de ses sessions SSH, et leurs blocs gardent leur hôte, même quand la sortie la plus ancienne a disparu. ([#574](https://github.com/marmotz/graphene-term/pull/574))
- La bannière indiquant que les blocs de commandes sont indisponibles sur un hôte n’affiche plus de caractères invisibles dans son motif. ([#574](https://github.com/marmotz/graphene-term/pull/574))
- Sous macOS, l'entrée **Quit** du menu d'application demande désormais confirmation quand un programme tourne encore, comme la fermeture de la fenêtre, et `Cmd+Q` suit vos raccourcis. ([#694](https://github.com/marmotz/graphene-term/pull/694))
- Corrige un plantage avec certaines images animées. ([#750](https://github.com/marmotz/graphene-term/pull/750))
- Une commande graphene ctl envoyée pendant le rattachement d'une fenêtre n'est plus refusée ([#753](https://github.com/marmotz/graphene-term/pull/753))
- Une valeur inconnue d'un effet, de l'intervalle des mises à jour ou de l'intégration SSH conserve la valeur précédente, et un réglage du mauvais type est signalé par un message clair ([#753](https://github.com/marmotz/graphene-term/pull/753))
- Les bandeaux en haut de la fenêtre s'affichent maintenant au-dessus de l'onglet des réglages au lieu de laisser une bande vide ([#753](https://github.com/marmotz/graphene-term/pull/753))
- Un onglet glissé le long de la barre masque maintenant les titres qu'il survole au lieu de se mélanger à eux. ([#756](https://github.com/marmotz/graphene-term/pull/756))

</details>

## 0.9.0 - 2026-12-25

### Nouveautés

- Pilotez Graphene depuis la ligne de commande et vos scripts avec `graphene ctl` : listez, ouvrez, divisez et fermez fenêtres, onglets et panneaux, saisissez-y du texte, lisez leur sortie et suivez les événements. Il permet aussi de lire, de saisir et de fermer dans les fenêtres gardées en arrière-plan. Le paramètre **Autoriser le pilotage** permet de le désactiver.
- Vue structurée : affichez une sortie JSON, YAML, TOML, CSV ou alignée en colonnes sous forme d'arbre ou de tableau, puis triez, filtrez, repliez, copiez ou exportez-la. Les sorties CSV, TSV, JSON Lines et les tableaux alignés peuvent être suivis pendant que la commande s'exécute.
- Le mode hints (`Ctrl+Shift+Space`) étiquette les URL, chemins de fichiers, identifiants, nombres et vos propres motifs à l'écran, pour les copier, les ouvrir ou les insérer au clavier. Un clic sur un chemin de fichier comme `src/main.rs:12:5` l'ouvre à sa ligne dans votre éditeur.
- Placez des signets sur les blocs de commande (`Ctrl+Shift+M`), nommez-les, listez-les et passez de l'un à l'autre. Les blocs marqués sont conservés quand l'historique est plein.
- Déclencheurs : surlignez du texte dans la sortie, recevez une notification du bureau ou placez un signet sur le bloc quand vos motifs correspondent. Créez-les dans les paramètres ou à partir d'une sélection.
- Associez des actions à des séquences de touches comme `Ctrl+A V`, et utilisez des modes où une seule touche redimensionne les panneaux, passe de l'un à l'autre, gère les onglets ou fait défiler, avec la liste des touches suivantes à l'écran.
- Recherchez dans les paramètres (`Ctrl+Shift+F`), avec les résultats surlignés ; leurs sections sont désormais classées en groupes titrés.

### Changements

- Les liens `file:` s'ouvrent désormais comme les chemins de fichiers : dans votre éditeur pour un fichier texte, ou selon votre règle pour son extension.

### Correctifs

- Les champs de texte (palette de commandes, saisie d'un nom, barre de recherche, valeurs des snippets) permettent de placer le curseur, de sélectionner, de copier et de coller.
- Faire défiler au-delà du début d'une longue sortie continue vers les commandes précédentes, une expression régulière commençant par `^` trouve toutes les lignes et les exports ANSI conservent les styles de soulignement.

<details>
<summary>Tous les changements</summary>

### Nouveautés

- Cliquez sur un chemin de fichier dans une sortie, comme `src/main.rs:12:5`, pour l'ouvrir à sa ligne dans votre éditeur, dans un panneau divisé pour un éditeur de terminal. ([#507](https://github.com/marmotz/graphene-term/pull/507))
- Les réglages ont une nouvelle section **Liens** : activez ou désactivez les chemins de fichiers cliquables et modifiez les règles qui choisissent comment les fichiers s’ouvrent selon leur extension. ([#507](https://github.com/marmotz/graphene-term/pull/507))
- Étiquetez les URL, identifiants, nombres et vos propres motifs à l'écran avec Ctrl+Shift+Space, puis copiez, ouvrez ou insérez-en un ou plusieurs au clavier. ([#508](https://github.com/marmotz/graphene-term/pull/508))
- Le mode hints étiquette aussi les chemins de fichiers existants affichés à l'écran, pour les copier, les insérer ou les ouvrir à leur ligne. ([#508](https://github.com/marmotz/graphene-term/pull/508))
- Vos propres motifs de hints se modifient dans la nouvelle section Hints des réglages. ([#508](https://github.com/marmotz/graphene-term/pull/508))
- Signets sur les blocs de commande : marquez-les par leur icône ou Ctrl+Shift+M, allez de signet en signet avec Ctrl+Alt+PageUp/PageDown, et gardez-les quand l'historique est plein. ([#513](https://github.com/marmotz/graphene-term/pull/513))
- Les signets, leurs noms et leurs blocs reviennent quand une fenêtre est reprise après un plantage, une fermeture qui garde ses programmes ou une mise à jour. ([#513](https://github.com/marmotz/graphene-term/pull/513))
- Listez les blocs marqués d'un panneau avec Ctrl+Alt+B ou la palette de commandes, filtrez-les et allez à l'un d'eux. ([#513](https://github.com/marmotz/graphene-term/pull/513))
- Nommez un signet : depuis le menu du clic droit ou la palette de commandes, ou par un double clic sur le nom, affiché en haut à droite du bloc. ([#513](https://github.com/marmotz/graphene-term/pull/513))
- Dans la vue structurée, repliez les nœuds d'un arbre, triez un tableau en cliquant sur un en-tête de colonne, et filtrez les lignes ou les nœuds depuis la ligne en tête de la vue. ([#515](https://github.com/marmotz/graphene-term/pull/515))
- Faites un clic droit dans la vue structurée pour copier une valeur, une ligne, un sous-arbre, un chemin jq ou toute la sortie, ou l'exporter en JSON, YAML, TOML, CSV ou Markdown, tel qu'affiché ou en entier. ([#515](https://github.com/marmotz/graphene-term/pull/515))
- Affiche une sortie JSON, YAML, TOML, CSV ou alignée en colonnes en arbre ou en tableau dans son bloc, par l'étiquette de sa ligne de commande, le menu du clic droit ou Ctrl+Shift+J. ([#515](https://github.com/marmotz/graphene-term/pull/515))
- Affiche la vue structurée d'une commande en cours pour le CSV, le TSV, le JSON Lines et les tableaux alignés ; elle suit la sortie au fur et à mesure. ([#515](https://github.com/marmotz/graphene-term/pull/515))
- Créer un trigger depuis le texte sélectionné, avec le menu du clic droit ou la palette de commandes. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- Recevez une notification quand la sortie d'une commande en cours correspond à un trigger, par exemple une demande de mot de passe ou la fin d'une compilation. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- Surlignez les correspondances de vos propres motifs, ou leur ligne entière, dans la sortie des commandes. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- Les déclencheurs peuvent poser un signet, à leur nom, sur le bloc de commande dont la sortie correspond. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- Activez ou désactivez les triggers prêts à l'emploi, et désactivez ou supprimez les vôtres, dans la section Triggers des paramètres. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- Écrivez vos propres triggers dans les paramètres, avec un aperçu en direct des lignes du panneau actif qui correspondent, ou personnalisez un trigger prêt à l'emploi. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- Liez des actions à des séquences de touches comme Ctrl+A V, et passez dans des modes où de simples touches redimensionnent les panneaux, les parcourent, gèrent les onglets ou font défiler (keybindings.toml). ([#519](https://github.com/marmotz/graphene-term/pull/519))
- Saisissez des séquences de touches dans les paramètres : cliquez sur +, tapez les touches, puis Entrée. Un raccourci qui commencerait aussi une séquence est refusé. ([#519](https://github.com/marmotz/graphene-term/pull/519))
- Gérez les modes dans la section Clavier des paramètres : modifiez leurs touches, choisissez celles qui quittent le mode, créez, renommez et supprimez vos modes, et rétablissez les modes intégrés. ([#519](https://github.com/marmotz/graphene-term/pull/519))
- Nouvelles actions à associer à une touche : défiler d'une ligne vers le haut ou le bas, et déplacer l'onglet vers la gauche ou la droite. ([#519](https://github.com/marmotz/graphene-term/pull/519))
- La palette de commandes propose d'entrer dans chaque mode, avec le raccourci qui y mène. ([#519](https://github.com/marmotz/graphene-term/pull/519))
- Pendant une séquence de touches ou dans un mode, un badge indique où vous en êtes et la liste des touches suivantes apparaît après un court délai. ([#519](https://github.com/marmotz/graphene-term/pull/519))
- Trouvez une action ou un mode depuis la recherche des paramètres : la liste des raccourcis ne garde que les actions trouvées, et les modes trouvés se déplient avec leurs touches. ([#525](https://github.com/marmotz/graphene-term/pull/525))
- Trouvez vos profils, layouts, snippets et triggers par leur nom depuis la recherche des paramètres, ainsi que les couleurs de l'éditeur de thème, les triggers prêts à l'emploi, les champs d'un profil ou d'un layout et les textes des autres listes. Un snippet trouvé s'affiche dans son emplacement, ses dossiers ouverts. ([#525](https://github.com/marmotz/graphene-term/pull/525))
- Recherchez dans les paramètres : le champ au-dessus de la barre latérale garde les sections qui contiennent un nom, un paramètre ou une clé du fichier de configuration. Il a le clavier à l'ouverture des paramètres, et `Ctrl+Shift+F` y revient. ([#525](https://github.com/marmotz/graphene-term/pull/525))
- Voyez ce qu'une recherche trouve dans les paramètres : le texte est surligné dans la page, qui défile jusqu'à la première correspondance. Les titres des cadres sont aussi cherchés. ([#525](https://github.com/marmotz/graphene-term/pull/525))
- La barre latérale des paramètres range ses sections dans des groupes titrés : Apparence, Terminal, Clavier et automatisation, Sessions et Application. ([#525](https://github.com/marmotz/graphene-term/pull/525))
- Pilotez Graphene depuis la ligne de commande : `graphene ctl list` liste les fenêtres, onglets et panneaux avec leurs identifiants, répertoires et commandes en cours, en arbre ou en JSON pour vos scripts, et restreint la liste avec `--match`. Le nouveau paramètre **Autoriser le pilotage** permet de le désactiver. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Pilotez une fenêtre fermée dont les programmes continuent en arrière-plan : `graphene ctl` lit ses panneaux (`get-text`), y tape du texte ou des touches (`send-text`, `send-key`) et les ferme (`close`) sans l'ouvrir, et `graphene ctl show` la rouvre. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Pilotez vos fenêtres depuis un script : `graphene ctl` ouvre des onglets (`new-tab`), divise, ferme les panneaux ou leur donne le focus (`split`, `close`, `focus`), et y tape du texte ou des touches (`send-text`, `send-key`). Choisissez la cible par identifiant ou avec `--match` ; les nouveaux identifiants sont affichés, en JSON avec `--json`. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Suivez ce qui se passe dans vos fenêtres depuis un script : `graphene ctl watch` affiche une ligne, ou un objet JSON avec `--json`, quand une commande se termine, quand une fenêtre, un onglet ou un panneau s'ouvre ou se ferme, et quand le focus change. `--event` ne garde que les types voulus. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Ouvrez une fenêtre depuis un script : `graphene ctl new-window` démarre Graphene si besoin, lance votre programme dans le dossier choisi et affiche les identifiants de la fenêtre, de l'onglet et du panneau. `graphene ctl new-tab` ouvre aussi une fenêtre quand aucune n'est ouverte. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Ouvrez vos profils et vos layouts depuis un script : `graphene ctl new-window`, `new-tab` et `split` acceptent `--profile <nom>`, `new-window --layout <nom>` ouvre une fenêtre sur un layout, et `open-layout <nom>` ajoute ses onglets à une fenêtre ouverte. Les identifiants de tous les onglets et panneaux ouverts sont affichés. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Lisez un panneau depuis un script : `graphene ctl get-text` affiche son écran, tout son historique (`--history`) ou un bloc de commande avec sa sortie et son code de sortie (`--block 1` pour le dernier), avec ses couleurs en ajoutant `--ansi`, ou en JSON avec `--json`. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Affichez ou masquez le quick terminal depuis un script : `graphene ctl show --match kind:quick` le fait apparaître, en le démarrant au besoin, et `graphene ctl hide --match kind:quick` le masque, quel que soit son état. ([#526](https://github.com/marmotz/graphene-term/pull/526))

### Changements

- Les liens `file:` vers un fichier s'ouvrent désormais comme les chemins de fichiers : dans votre éditeur pour un fichier texte, ou selon votre règle pour son extension. ([#507](https://github.com/marmotz/graphene-term/pull/507))
- Le champ du motif, dans l'éditeur de trigger, prend toute la largeur et passe à la ligne. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- La barre latérale de l'onglet des réglages est plus large. ([#518](https://github.com/marmotz/graphene-term/pull/518))

### Correctifs

- Cliquez dans le champ de la palette de commandes, de la boîte de nommage, de la barre de recherche ou dans une valeur de snippet pour y placer le curseur. ([#514](https://github.com/marmotz/graphene-term/pull/514))
- Dans la palette de commandes et la boîte qui nomme un onglet, un signet ou une disposition, déplacez le curseur, sélectionnez, copiez, coupez et collez pour corriger le texte saisi. ([#514](https://github.com/marmotz/graphene-term/pull/514))
- Dans la barre de recherche, sélectionnez une partie du texte, déplacez-vous par mot, copiez et coupez pour corriger la requête saisie. ([#514](https://github.com/marmotz/graphene-term/pull/514))
- Dans les valeurs d'un snippet, sélectionnez une partie du texte, déplacez-vous par mot, copiez, coupez et collez. ([#514](https://github.com/marmotz/graphene-term/pull/514))
- Au début d'une longue sortie de commande, le défilement continue vers les commandes précédentes. ([#517](https://github.com/marmotz/graphene-term/pull/517))
- La recherche dans l'historique d'une expression régulière commençant par ^ trouve désormais toutes les lignes, et non plus seulement les premières. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- La notification d'un trigger n'est plus remplacée par celle de la fin de la commande. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- L'export des blocs de commande en texte ANSI garde les soulignements doubles, ondulés, pointillés et en tirets au lieu de les rendre simples. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Quitter le quick terminal pendant qu'il est affiché ne le fait plus glisser de nouveau à l'écran avant de demander la confirmation. ([#526](https://github.com/marmotz/graphene-term/pull/526))

</details>

## 0.8.0 - 2026-12-14

### Nouveautés

- Les blocs de commande et l'éditeur de saisie fonctionnent dans les sessions SSH, sans rien installer sur l'hôte distant.
- Les profils définissent la commande, le dossier, les variables, les couleurs et la police d'un panneau, et des règles peuvent changer d'elles-mêmes les couleurs et la police, par exemple quand vous êtes root ou sur un hôte ssh donné.
- Les dispositions décrivent les onglets, les divisions et ce que chaque panneau lance ; ouvrez-les au démarrage ou depuis la fenêtre. Les profils et les dispositions se modifient dans les paramètres.
- Exportez des blocs de commande en Markdown, en HTML en couleurs, en texte ANSI ou en image PNG, et sélectionnez plusieurs blocs pour les copier ou les replier ensemble.

### Changements

- Le paramètre `window.startup` remplace `window.restore_session` ; une configuration existante est mise à jour au lancement.

### Correctifs

- Les fichiers de configuration qui sont des liens symboliques le restent quand Graphene les enregistre, et sont rechargés quand leur cible change.

<details>
<summary>Tous les changements</summary>

### Nouveautés

- Les blocs de commande et l'éditeur de saisie fonctionnent désormais dans les sessions SSH, sans rien installer sur l'hôte distant. Le mode et les exceptions par hôte se règlent dans la section SSH des réglages. ([#501](https://github.com/marmotz/graphene-term/pull/501))
- Une section Layouts des réglages crée, renomme et modifie les layouts sur un aperçu à l'échelle, ou enregistre la fenêtre ouverte comme layout. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Modifiez les profils et leurs règles de changement automatique dans les réglages : créez, dupliquez, renommez et supprimez des profils, réglez leur commande, répertoire, variables, thème, police et couleurs, et ordonnez les règles. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Layouts : décrivez des onglets, des splits et ce que lance chaque panneau dans un fichier du dossier `layouts`, à ouvrir en nouveaux onglets ou à capturer depuis la fenêtre. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Ouvrez un layout au lancement avec `graphene --layout <nom>`, ou choisissez ce qu'ouvre un lancement : un layout par défaut, une liste qui demande, la dernière session ou une fenêtre vide. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Ouvrez un layout ou un panneau d'un profil depuis le menu à côté du + de la barre d'onglets, la palette de commandes ou un raccourci à vous. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Les profils peuvent définir un thème et des couleurs à eux : leurs panneaux les prennent, par exemple un fond rouge pour la production. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Profils : nommez une commande, un répertoire et des variables d'environnement dans un fichier du dossier `profiles`, et choisissez dans les paramètres celui des nouveaux panneaux. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Les profils peuvent définir une police et une taille à eux : leurs panneaux les utilisent, et le zoom d'un panneau s'ajoute par-dessus. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Des règles peuvent changer d'elles-mêmes les couleurs et la police d'un panneau, selon l'utilisateur, l'hôte ssh, le répertoire ou la commande en cours : par exemple un fond rouge tant que vous êtes root. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Exportez les blocs de commande sélectionnés, ou le dernier, en Markdown, HTML en couleurs, texte ANSI ou image PNG, depuis une fenêtre avec aperçu (Ctrl+Shift+Alt+S ou le menu du clic droit). ([#504](https://github.com/marmotz/graphene-term/pull/504))
- Enregistrez les blocs de commande exportés dans un fichier depuis la fenêtre d'export. ([#504](https://github.com/marmotz/graphene-term/pull/504))
- Sélectionnez plusieurs blocs de commande avec Maj ou Ctrl + clic sur leur barre d'état, puis copiez-les ou repliez-les ensemble. ([#504](https://github.com/marmotz/graphene-term/pull/504))

### Changements

- Plusieurs bandeaux peuvent s'afficher en même temps, empilés en haut de la fenêtre : une erreur de configuration ne masque plus le bandeau de redémarrage ou de mise à jour. ([#499](https://github.com/marmotz/graphene-term/pull/499))
- Le réglage `window.startup` remplace `window.restore_session` ; une configuration existante est mise à jour au lancement. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- La palette de commandes et le popup des snippets ont des marges plus larges, et les effets visuels ne déforment plus le popup des snippets. ([#504](https://github.com/marmotz/graphene-term/pull/504))

### Correctifs

- Corrige certains libellés de groupes des paramètres en anglais (Royaume-Uni). ([#503](https://github.com/marmotz/graphene-term/pull/503))
- Les fichiers de configuration qui sont des liens symboliques, vers un dépôt de dotfiles par exemple, restent des liens quand Graphene les enregistre, et sont rechargés quand leur cible change. ([#505](https://github.com/marmotz/graphene-term/pull/505))

</details>

## 0.7.0 - 2026-12-11

### Nouveautés

- Snippets : enregistrez vos commandes, organisez-les dans les paramètres et insérez-les avec `Ctrl+Shift+S` ou la palette de commandes, en remplissant au passage leurs paramètres `{{name}}`.
- Effets visuels : l'aspect d'un vieil écran cathodique, un curseur qui glisse ou s'estompe, ou vos propres shaders WGSL.
- Après une mise à jour, un **Journal des versions** dans le panneau d'aide liste les changements ; rouvrez-le à tout moment, ou désactivez-le dans les paramètres.
- Redémarrez Graphene sans arrêter vos programmes, avec `graphene --restart` ou la palette de commandes.

### Changements

- Les paramètres sont plus lisibles, avec des icônes, des cadres et des explications plus courtes ; les raccourcis clavier sont désormais dans la section **Clavier**.

### Correctifs

- Après un redémarrage ou à la reprise d'une fenêtre détachée, le contenu du terminal revient tel qu'il était, y compris les barres de progression et ce qui est redessiné sur place.
- À l'invite, `Ctrl+A` sélectionne seulement votre commande, la copie d'une commande de plusieurs lignes dans fish n'ajoute plus d'espaces, et l'onglet des paramètres retient où vous en étiez.

<details>
<summary>Tous les changements</summary>

### Nouveautés

- Après une mise à jour, le panneau d'aide s'ouvre sur un **Journal des versions** qui liste ce qui a changé depuis la dernière version lancée : les nouveautés d'abord, les changements incompatibles sur un bandeau mis en évidence, chaque groupe avec sa propre icône, et un lien vers tout l'historique. La page est aussi dans le menu des pages du panneau d'aide. ([#477](https://github.com/marmotz/graphene-term/pull/477))
- Nouveau réglage **Afficher les nouveautés après une mise à jour** (`updates.whats_new`, activé par défaut) : désactivez-le pour que Graphene n'ouvre plus la liste des changements au premier lancement d'une version plus récente. Il n'utilise pas le réseau, même avec la recherche de mises à jour désactivée. ([#477](https://github.com/marmotz/graphene-term/pull/477))
- Rouvrez à tout moment le journal des versions en entier : l'action **Journal des versions** de la palette de commandes (sans raccourci par défaut), le menu des pages du panneau d'aide, ou un bouton sous les paramètres **Mises à jour**. ([#477](https://github.com/marmotz/graphene-term/pull/477))
- Redémarrez Graphene à la demande sans arrêter vos programmes : lancez `graphene --restart` depuis n'importe quel terminal, ou la nouvelle action « Restart Graphene » de la palette de commandes. Les fenêtres attachées se rouvrent avec leurs onglets, leurs panneaux et leurs programmes en cours. ([#477](https://github.com/marmotz/graphene-term/pull/477))
- Créez et modifiez vos snippets dans la nouvelle section Snippets de l'onglet des paramètres : ajoutez des dossiers de snippets, créez dossiers, fichiers et snippets, et remplissez un formulaire avec la commande, ses paramètres et ses détails. ([#478](https://github.com/marmotz/graphene-term/pull/478))
- Insérez des commandes enregistrées, les snippets, depuis la palette de commandes : Ctrl+Shift+S liste les snippets du dossier courant, et Entrée en place un au prompt. ([#478](https://github.com/marmotz/graphene-term/pull/478))
- Les snippets avec des paramètres {{nom}} ouvrent une popup avant d'être insérés : remplissez chaque valeur (qui commence par son défaut) dans la commande elle-même, puis appuyez sur Entrée. ([#478](https://github.com/marmotz/graphene-term/pull/478))
- Choisissez les effets de curseur et de fenêtre dans les réglages, dans une nouvelle section Effets ([#490](https://github.com/marmotz/graphene-term/pull/490))
- Donnez à la fenêtre l'aspect d'un ancien écran cathodique, ou appliquez-lui votre propre shader WGSL : réglez window dans la section [effects]. ([#490](https://github.com/marmotz/graphene-term/pull/490))
- Deux effets de curseur, désactivés par défaut (cursor dans la section [effects]) : glide fait glisser le curseur jusqu'à sa nouvelle place, fade adoucit son clignotement. ([#490](https://github.com/marmotz/graphene-term/pull/490))
- Écrivez votre propre effet de curseur en shader WGSL : indiquez son chemin dans la section [effects], il est rechargé dès que vous l'enregistrez. ([#490](https://github.com/marmotz/graphene-term/pull/490))
- La palette de commandes a une entrée « Insérer un snippet » qui ouvre la liste de vos snippets. ([#498](https://github.com/marmotz/graphene-term/pull/498))

### Changements

- Dans les paramètres, chaque section de la liste a une icône, et la liste se détache sur son propre fond. ([#494](https://github.com/marmotz/graphene-term/pull/494))
- L'effet du curseur se choisit aussi dans la section Curseur des paramètres, l'effet de fenêtre et sa zone dans la section Fenêtre. ([#494](https://github.com/marmotz/graphene-term/pull/494))
- Les raccourcis clavier font maintenant partie de la section **Clavier** des paramètres, sous les réglages du clavier. ([#494](https://github.com/marmotz/graphene-term/pull/494))
- Les paramètres de chaque section sont regroupés dans des cadres, titrés dans Fenêtre, Notifications et Quick terminal, avec des explications plus courtes. ([#494](https://github.com/marmotz/graphene-term/pull/494))
- La section Snippets de l'onglet des paramètres montre des catégories au lieu des fichiers : choisissez un emplacement, recherchez, rangez les snippets dans des catégories et des sous-catégories, déplacez-les, et repliez les champs facultatifs dans les Options avancées. ([#496](https://github.com/marmotz/graphene-term/pull/496))
- Les paramètres d'un snippet se remplissent maintenant dans la commande elle-même, dans une seule popup qui montre les valeurs en couleur, le paramètre actif et son aide. ([#498](https://github.com/marmotz/graphene-term/pull/498))
- Le popup des snippets reprend les effets visuels du terminal : l'effet de fenêtre le couvre et l'effet de curseur suit son curseur de saisie. ([#498](https://github.com/marmotz/graphene-term/pull/498))

### Correctifs

- Après un redémarrage (mise à jour, plantage) ou la reprise d'une fenêtre détachée, le contenu du terminal revient tel qu'il était, y compris ce que les programmes redessinent sur place (barres de progression, boîtes de téléchargement). ([#477](https://github.com/marmotz/graphene-term/pull/477))
- L'onglet des paramètres garde votre position : en y revenant, vous retrouvez la section, le défilement, le filtre des raccourcis, les groupes dépliés et les dossiers de snippets repliés. ([#493](https://github.com/marmotz/graphene-term/pull/493))
- Ctrl+A à l'invite sélectionne désormais uniquement la commande saisie, sans le texte de l'invite devant elle. ([#495](https://github.com/marmotz/graphene-term/pull/495))
- Dans fish, copier une commande sur plusieurs lignes n'inclut plus les blancs que fish dessine devant ses lignes suivantes. ([#495](https://github.com/marmotz/graphene-term/pull/495))

</details>

## 0.6.1 - 2026-12-07

### Sécurité

- Un programme partageant votre compte utilisateur ne peut plus faire planter Graphene avec un message JSON forgé sur le socket de multiplexage (serde_json 1.0.157, avis RUSTSEC-2026-0649 et RUSTSEC-2026-0650).

### Correctifs

- La vérification des mises à jour reprend au lancement suivant après une horloge système déréglée.

<details>
<summary>Tous les changements</summary>

### Correctifs

- Après une horloge système erronée, Graphene vérifie de nouveau les mises à jour au prochain lancement, au lieu de rester muet jusqu'à ce que la date enregistrée soit passée. ([#456](https://github.com/marmotz/graphene-term/pull/456))
- Sécurité : un programme qui partage le compte utilisateur ne peut plus faire planter Graphene avec un message JSON forgé sur la socket du multiplexage, qui contournait la limite d'imbrication de l'analyseur jusqu'au débordement de la pile. L'analyseur JSON passe à serde_json 1.0.157, ce qui clôt les avis RUSTSEC-2026-0649 et RUSTSEC-2026-0650. ([#458](https://github.com/marmotz/graphene-term/pull/458))

</details>

## 0.6.0 - 2026-12-06

### Nouveautés

- L'aide dans Graphene : le guide d'utilisation avec recherche (`Ctrl+Shift+F1`), un aide-mémoire de vos raccourcis (`Ctrl+Shift+?`), une page de bienvenue, des astuces occasionnelles et la description de chaque paramètre.
- Le guide d'utilisation est désormais disponible en espagnol, en allemand et en italien, traduit par une IA et pas encore relu.
- Les utilisateurs d'Arch Linux peuvent installer Graphene depuis l'AUR (`graphene-term-bin`).

### Changements

- Après une mise à jour, une bannière propose de redémarrer, et toutes les fenêtres ainsi que le terminal rapide reviennent sur la nouvelle version avec leurs onglets et leurs programmes en cours.
- L'archive Linux d'une version s'appelle désormais `graphene-v<version>-x86_64-linux-gnu.tar.gz`, sans `unknown`.

### Correctifs

- Sous Linux, après qu'une mise à jour a remplacé l'exécutable en cours, les nouvelles fenêtres et le terminal rapide s'ouvrent à nouveau ; ouvrir une fenêtre ne prend plus les onglets du terminal rapide et ne laisse plus de fenêtre vide.
- L'onglet des paramètres affiche le bon pointeur, et les boutons de la bannière comme `Ctrl+Shift+Q` y fonctionnent. Les textes de l'interface ne perdent plus les lettres liées par la police, comme le i de « fi ».

<details>
<summary>Tous les changements</summary>

### Nouveautés

- Quittez le terminal rapide avec `graphene --quick-quit`, ou avec **Quit the quick terminal** dans sa palette de commandes et son menu contextuel. Une confirmation est demandée lorsqu'un programme tourne encore. ([#337](https://github.com/marmotz/graphene-term/pull/337))
- Redémarrez Graphene depuis la fenêtre dès qu'une version plus récente est installée : un bandeau le propose dans chaque fenêtre et dans le terminal rapide, et les onglets reviennent sur la nouvelle version avec leurs programmes toujours en cours. ([#337](https://github.com/marmotz/graphene-term/pull/337))
- Les utilisateurs d'Arch Linux peuvent installer Graphene depuis l'AUR avec `paru -S graphene-term-bin` (ou `yay`), et recevoir les nouvelles versions avec les mises à jour de leur système. ([#450](https://github.com/marmotz/graphene-term/pull/450))
- La liste des raccourcis des réglages est groupée par catégorie (onglets, panneaux, presse-papiers, blocs, défilement et recherche, police, application) : chaque groupe se replie ou se déplie depuis son titre, qui affiche son nombre d'actions, « Tout déplier » et « Tout replier » se trouvent à côté du filtre, et un filtre déplie les groupes où il trouve des actions. ([#452](https://github.com/marmotz/graphene-term/pull/452))
- Au premier lancement, le panneau d'aide s'ouvre sur une courte page d'accueil des fonctions clés, avec leurs raccourcis. Rouvrez-la avec Page d'accueil dans la palette de commandes, ou désactivez-la avec la nouvelle section Aide des réglages (help.tips). ([#454](https://github.com/marmotz/graphene-term/pull/454))
- Chaque réglage de l'onglet des réglages dit désormais ce qu'il fait et donne sa valeur par défaut, avec un lien En savoir plus qui ouvre le panneau d'aide sur ce réglage. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- De temps en temps, une courte astuce s'affiche en bas à droite de la fenêtre lorsqu'une fonction devient utile, par exemple après votre première division, une longue commande ou un long défilement vers le haut : ce qu'elle fait, ses raccourcis et un lien vers son aide. Chaque astuce ne s'affiche qu'une fois ; désactivez-les avec help.tips = false. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- Appuyez sur Ctrl+Maj+? pour ouvrir dans le panneau d'aide un aide-mémoire de tous les raccourcis clavier, avec vos propres changements, groupés et filtrables, et un bouton Modifier qui ouvre les réglages des raccourcis. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- Lisez le guide de l'utilisateur sans quitter Graphene : Ctrl+Maj+F1, ou Aide dans la palette de commandes, l'ouvre dans un panneau redimensionnable à droite de la fenêtre, sur la dernière page lue. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- Recherchez dans le panneau d'aide : le champ sous ses boutons trouve un texte dans toutes les pages du guide, quelles que soient la casse et les accents, et ouvre la section choisie avec les occurrences surlignées. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- La palette de commandes indique désormais ce que fait l'action sélectionnée sous son nom, et F1 ouvre sa section du guide de l'utilisateur dans le panneau d'aide. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- Le panneau d'aide se lit plus facilement, avec des titres, du code, des tableaux et des liens plus clairs, et un bouton dans son en-tête le fait passer d'un thème clair à un thème sombre. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- Le guide de l'utilisateur est désormais disponible en espagnol, en allemand et en italien, dans le panneau d'aide et en ligne, traduit par une IA et pas encore relu. ([#454](https://github.com/marmotz/graphene-term/pull/454))

### Changements

- Après une mise à jour, chaque fenêtre ouverte et le terminal rapide reviennent sur la nouvelle version avec leurs onglets et leurs programmes en cours, dès que l'un d'eux redémarre ou qu'une fenêtre de la nouvelle version s'ouvre. Ils ne perdent plus leurs panneaux. ([#337](https://github.com/marmotz/graphene-term/pull/337))
- L'archive Linux d'une version s'appelle désormais `graphene-v<version>-x86_64-linux-gnu.tar.gz`, sans `unknown`. ([#453](https://github.com/marmotz/graphene-term/pull/453))

### Correctifs

- Sous Linux, un Graphene qui tournait quand une mise à jour a remplacé son exécutable peut de nouveau ouvrir de nouvelles fenêtres et démarrer le terminal rapide. ([#337](https://github.com/marmotz/graphene-term/pull/337))
- L'ouverture d'une fenêtre ne prend plus les onglets d'un terminal rapide en cours, et une fenêtre gardée en arrière-plan qui a déjà été reprise n'ouvre plus une fenêtre vide à sa place. ([#337](https://github.com/marmotz/graphene-term/pull/337))
- Au-dessus de l'onglet des réglages, le pointeur prend tout de suite la forme de ce qui se trouve dessous (flèche, main, curseur de texte dans un champ), au lieu de garder le curseur de texte du terminal caché derrière jusqu'à ce que la fenêtre perde le focus. ([#452](https://github.com/marmotz/graphene-term/pull/452))
- L'onglet des réglages affiche le pointeur en flèche sur ses titres et ses libellés, au lieu du curseur de texte ; leur texte reste sélectionnable. ([#452](https://github.com/marmotz/graphene-term/pull/452))
- Ctrl+Maj+Q (Quitter) fonctionne désormais pendant que l'onglet des réglages est affiché. ([#451](https://github.com/marmotz/graphene-term/pull/451))
- Les textes de l'interface ne perdent plus les lettres liées par la police, comme le i de « fi » dans un titre d'onglet ou un menu. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- Les boutons du bandeau fonctionnent pendant que l'onglet des réglages est affiché. ([#454](https://github.com/marmotz/graphene-term/pull/454))

</details>

## 0.5.1 - 2026-12-04

### Changements

- Quand Graphene refuse son dossier d'exécution, la bannière nomme le dossier et la raison, et une bannière trop longue pour la fenêtre garde ses boutons accessibles.

### Correctifs

- Gestion des fichiers plus stricte : un dossier des sockets et des scripts qui est un lien symbolique ou appartient à un autre utilisateur est refusé, un dossier trop ouvert est fermé aux autres utilisateurs, et les erreurs d'images Kitty ne décrivent plus les fichiers locaux.
- Le débit des notifications du bureau est limité, pour qu'un programme en boucle n'inonde plus le bureau ; la limite se règle dans les paramètres.
- Un gros collage ne bloque plus les autres fenêtres, et la reprise d'une fenêtre à la longue sortie ne conserve plus la mémoire du transfert.

<details>
<summary>Tous les changements</summary>

### Changements

- Lorsque Graphene refuse son dossier d'exécution (un lien symbolique, un non-dossier ou un dossier d'un autre utilisateur), le bandeau des fenêtres qui exécutent elles-mêmes leurs programmes nomme le dossier et la raison. Un bandeau trop long pour la fenêtre est désormais coupé par une ellipse, afin que ses boutons restent accessibles. ([#323](https://github.com/marmotz/graphene-term/pull/323))

### Correctifs

- Images Kitty : lorsque le fichier ou la mémoire partagée d'une image est inutilisable, les programmes reçoivent toujours la même erreur, comme l'exige le protocole, qui ne décrit donc plus les fichiers locaux. Un chemin remplacé par un lien symbolique pendant le chargement de l'image est refusé. ([#319](https://github.com/marmotz/graphene-term/pull/319))
- Le dossier des sockets et des scripts d'intégration du shell est désormais refusé s'il est un lien symbolique ou appartient à un autre utilisateur, et un dossier à vous trop ouvert est fermé aux autres utilisateurs au lieu de désactiver l'intégration du shell. ([#323](https://github.com/marmotz/graphene-term/pull/323))
- Une fenêtre qui envoie beaucoup de données d'un coup, comme un gros collage, ne retient plus les autres fenêtres et leurs programmes. ([#324](https://github.com/marmotz/graphene-term/pull/324))
- La reprise d'une fenêtre détachée avec une longue sortie ne laisse plus Graphene garder la mémoire utilisée pour la transférer. ([#324](https://github.com/marmotz/graphene-term/pull/324))
- Limitation des notifications envoyées au bureau : un programme qui boucle sur des notifications ou sur la sonnerie ne le submerge plus. Chaque panneau peut envoyer 5 notifications d'affilée, puis une par seconde, et la dernière n'est jamais perdue tant que le panneau reste ouvert et non vu. Le compteur sur l'icône de la fenêtre et les demandes d'attention suivent la même limite. Modifiez-la dans la section Notifications de l'onglet des réglages, ou avec `burst_count` et `per_second` dans `[notifications.rate_limit]` ; `per_second = 0` la désactive. ([#325](https://github.com/marmotz/graphene-term/pull/325))
- Les échecs qui ne laissaient aucune trace sont désormais écrits dans le journal : un changement de thème refusé ou un terminal qui ne peut pas être réveillé en avertissements, et les échecs secondaires (un dossier de thèmes illisible, un fichier temporaire impossible à supprimer, le serveur d'arrière-plan qui ne répond pas) au niveau debug. ([#329](https://github.com/marmotz/graphene-term/pull/329))
- Lorsqu'un programme ne peut pas écrire dans le presse-papiers (OSC 52), ou que le presse-papiers ne peut pas être lu pour un collage, Graphene écrit désormais un avertissement dans son journal au lieu d'échouer en silence. ([#329](https://github.com/marmotz/graphene-term/pull/329))
- Une version compilée depuis les sources ne partage plus son processus d'arrière-plan avec une version installée : ses programmes continuent de tourner quand sa fenêtre se ferme, au lieu que le bandeau annonce leur arrêt. ([#330](https://github.com/marmotz/graphene-term/pull/330))

</details>

## 0.5.0 - 2026-11-28

### Nouveautés

- Fenêtres détachées : un serveur de multiplexage permet de les reprendre plus tard.
- Clavier et saisie : le protocole clavier kitty, modifyOtherKeys et la prise en charge des méthodes de saisie (IME).
- L'interface est disponible en espagnol, en allemand et en italien, avec des variantes et des formats régionaux.
- Cherchez dans l'historique d'un panneau, réglez la taille de police de chaque panneau et gardez la fenêtre ouverte après un programme avec `-E`.
- Le terminal rapide peut être activé ou désactivé et il est restauré avec la session ; un bouton « + » ajoute un raccourci dans les paramètres.

### Correctifs

- La navigation entre blocs peut sélectionner le bloc courant, et le terminal rapide ne plante plus après un changement de taille dans les paramètres.

<details>
<summary>Tous les changements</summary>

### Nouveautés

- **mux:** serveur de multiplexage, fenêtres détachées et rattachement ([#286](https://github.com/marmotz/graphene-term/pull/286))
- **keyboard:** protocole clavier kitty et modifyOtherKeys ([#285](https://github.com/marmotz/graphene-term/pull/285))
- **input:** prise en charge des méthodes de saisie (IME) ([#284](https://github.com/marmotz/graphene-term/pull/284))
- **i18n:** fichiers Fluent, variantes régionales et formats, espagnol, allemand et italien ([#283](https://github.com/marmotz/graphene-term/pull/283))
- **quick-terminal:** ajout d'un interrupteur pour activer le terminal rapide ([#282](https://github.com/marmotz/graphene-term/pull/282))
- **search:** recherche dans l'historique du panneau ([#278](https://github.com/marmotz/graphene-term/pull/278))
- **settings:** bouton « + » en ligne pour ajouter un raccourci ([#274](https://github.com/marmotz/graphene-term/pull/274))
- **cli:** garde la fenêtre ouverte après le programme avec -E ([#272](https://github.com/marmotz/graphene-term/pull/272))
- **pane-font-size:** taille de police par panneau ([#271](https://github.com/marmotz/graphene-term/pull/271))
- **quick-terminal:** restauration du terminal rapide avec la session ([#270](https://github.com/marmotz/graphene-term/pull/270))

### Changements

- **input:** lien vers la recherche dans l'historique depuis la section des méthodes de saisie ([#287](https://github.com/marmotz/graphene-term/pull/287))
- **agents:** exiger la mise à jour des docs et des README à chaque changement ([3246bcd](https://github.com/marmotz/graphene-term/commit/3246bcdad6d477e96fcfdfb16980de2c7a68abdc))

### Correctifs

- **blocks:** la navigation entre blocs sélectionne le bloc courant ([#281](https://github.com/marmotz/graphene-term/pull/281))
- **quick-terminal:** ne plante plus après un changement de taille dans les réglages ([#269](https://github.com/marmotz/graphene-term/pull/269))

</details>

## 0.4.0 - 2026-11-26

### Nouveautés

- Restaurez la session au lancement et démarrez le terminal rapide avec la session.
- Les paramètres s'affichent dans un onglet de la fenêtre, et les blocs de commande sont des cartes translucides.

### Correctifs

- `--help` affiche l'aide et les arguments inconnus sont refusés ; le terminal rapide en pleine hauteur reste à côté des panneaux du bureau, et son écran se choisit dans une liste.

<details>
<summary>Tous les changements</summary>

### Nouveautés

- **blocks:** cartes de blocs translucides ([#253](https://github.com/marmotz/graphene-term/pull/253))
- **quick-terminal-autostart:** démarrage du terminal rapide avec la session ([#254](https://github.com/marmotz/graphene-term/pull/254))
- **session-restore:** restauration de la session au lancement ([#241](https://github.com/marmotz/graphene-term/pull/241))
- **settings:** affichage des réglages dans un onglet de la fenêtre ([#264](https://github.com/marmotz/graphene-term/pull/264))

### Correctifs

- **cli:** affichage de l'aide avec --help et rejet des arguments inconnus ([#265](https://github.com/marmotz/graphene-term/pull/265))
- **quick-terminal:** garde le terminal rapide pleine hauteur à côté des panneaux du bureau ([#262](https://github.com/marmotz/graphene-term/pull/262))
- **settings:** choix de l'écran du terminal rapide dans une liste ([#242](https://github.com/marmotz/graphene-term/pull/242))

</details>

## 0.3.0 - 2026-11-22

### Nouveautés

- Terminal rapide déroulant.
- Notifications du bureau, compteurs de non-vus et indicateur de progression (OSC 9;4).
- Ligatures et fonctionnalités OpenType de la police, et recherche dans la liste des raccourcis.

<details>
<summary>Tous les changements</summary>

### Nouveautés

- **quick-terminal:** terminal rapide déroulant ([#240](https://github.com/marmotz/graphene-term/pull/240))
- **progress:** indicateur de progression OSC 9;4 ([#239](https://github.com/marmotz/graphene-term/pull/239))
- **font:** ligatures et fonctions OpenType ([#238](https://github.com/marmotz/graphene-term/pull/238))
- **notifications:** notifications de bureau et compteurs de non-vus ([#237](https://github.com/marmotz/graphene-term/pull/237))
- **settings:** recherche dans la liste des raccourcis par nom ou par raccourci ([#235](https://github.com/marmotz/graphene-term/pull/235))

</details>

## 0.2.1 - 2026-11-21

### Changements

- Affichage et démarrage plus rapides.

<details>
<summary>Tous les changements</summary>

### Changements

- rendu et démarrage plus rapides, découpage des gros modules ([#168](https://github.com/marmotz/graphene-term/pull/168))

</details>

## 0.2.0 - 2026-11-20

### Nouveautés

- Éditeur de thèmes personnalisés.
- Diffusez votre saisie vers plusieurs panneaux (`Ctrl+Shift+B`) et gardez vos raccourcis dans un fichier `keybindings.toml` dédié.

<details>
<summary>Tous les changements</summary>

### Nouveautés

- éditeur de thème personnalisé ([#167](https://github.com/marmotz/graphene-term/pull/167))
- diffusion aux panneaux (Ctrl+Maj+B) ([#158](https://github.com/marmotz/graphene-term/pull/158))
- fichier keybindings.toml dédié ([#157](https://github.com/marmotz/graphene-term/pull/157))

### Changements

- documentation publique et comparaison des terminaux ([#151](https://github.com/marmotz/graphene-term/pull/151))

### Correctifs

- **update:** ne plus notifier les builds de développement de leur propre version publiée ([bb8bdaa](https://github.com/marmotz/graphene-term/commit/bb8bdaa7fb61ebc45f67923af69358876255a211))

</details>

## 0.1.3 - 2026-11-18

### Nouveautés

- Réorganisez les panneaux à la souris.

<details>
<summary>Tous les changements</summary>

### Nouveautés

- réorganisation des panneaux à la souris ([#138](https://github.com/marmotz/graphene-term/pull/138))

</details>

## 0.1.2 - 2026-11-18

### Correctifs

- Les lignes de commande abandonnées ou vides ont leur propre bloc, et les panneaux du bord se redimensionnent depuis le séparateur opposé.
- Meilleurs empaquetage de l'application et démarrage du shell sous macOS.

<details>
<summary>Tous les changements</summary>

### Nouveautés

- chevron de repli animé dans la carte ([#131](https://github.com/marmotz/graphene-term/pull/131))

### Changements

- tests d'injection du shell indépendants de la plateforme ([#123](https://github.com/marmotz/graphene-term/pull/123))

### Correctifs

- les lignes de commande abandonnées et vides ont leur propre bloc ([#132](https://github.com/marmotz/graphene-term/pull/132))
- redimensionnement des panneaux de bord depuis le séparateur opposé ([#122](https://github.com/marmotz/graphene-term/pull/122))
- **macos:** amélioration du paquetage de l'application et du démarrage du shell ([706d569](https://github.com/marmotz/graphene-term/commit/706d569da57474b3c09c9ffcd303d39c450c6a1e))

</details>

## 0.1.1 - 2026-11-16

### Correctifs

- Corrige les paquets Linux publiés : ils sont construits sur Ubuntu 24.04, et le paquet Arch accepte les sommes de contrôle contenant des chemins.

<details>
<summary>Tous les changements</summary>

### Correctifs

- **release:** compilation des paquets Linux sur ubuntu-24.04 ([#121](https://github.com/marmotz/graphene-term/pull/121))
- **arch:** acceptation des sommes de contrôle de version avec chemins ([#120](https://github.com/marmotz/graphene-term/pull/120))

</details>

## 0.1.0 - 2026-11-15

### Nouveautés

- Première version : un émulateur de terminal utilisant le GPU, avec onglets, panneaux divisés, palette de commandes et menus contextuels.
- Blocs de commande et éditeur de saisie enrichi à l'invite.
- Images en ligne, liens cliquables, transmission de la souris aux programmes, et sélection à la souris avec copier et coller.
- Une fenêtre de paramètres avec rechargement à chaud et suivi de l'apparence du système, une bannière de mise à jour et des versions macOS.

<details>
<summary>Tous les changements</summary>

### Nouveautés

- **release:** ajout des builds macOS et des notes de version par catégorie ([1eadb44](https://github.com/marmotz/graphene-term/commit/1eadb44782498233919d775dac61af8d2f1966e9))
- ajout de menus contextuels pour les panneaux et les onglets ([#111](https://github.com/marmotz/graphene-term/pull/111))
- **settings:** fermeture de la fenêtre des réglages avec Échap ([#110](https://github.com/marmotz/graphene-term/pull/110))
- **palette:** ne liste que les commandes autorisées par le contexte courant ([#108](https://github.com/marmotz/graphene-term/pull/108))
- **settings:** ajout d'une fenêtre de réglages modifiable ([#106](https://github.com/marmotz/graphene-term/pull/106))
- réglages de configuration, rechargement à chaud et apparence du système ([#91](https://github.com/marmotz/graphene-term/pull/91))
- images en ligne et liens cliquables ([#84](https://github.com/marmotz/graphene-term/pull/84))
- onglets, panneaux divisés et palette de commandes ([#83](https://github.com/marmotz/graphene-term/pull/83))
- éditeur de saisie riche à l'invite ([#82](https://github.com/marmotz/graphene-term/pull/82))
- **blocks:** blocs de commande, un terminal par bloc ([#81](https://github.com/marmotz/graphene-term/pull/81))
- rapport des événements souris ([#61](https://github.com/marmotz/graphene-term/pull/61))
- bandeau de notification de mise à jour ([#60](https://github.com/marmotz/graphene-term/pull/60))
- **selection:** n'efface la sélection que lorsque son texte change vraiment ([4f78a86](https://github.com/marmotz/graphene-term/commit/4f78a8638043f0c839bd13cac6559a01733e46b9))
- **selection:** défilement automatique pendant le glissement au-delà des bords de la grille ([2797e76](https://github.com/marmotz/graphene-term/commit/2797e76c84b9121f81f99909db54f62f75cc3b67))
- **selection:** ajout de la sélection à la souris, de la copie et du collage de la sélection primaire ([c8b4b83](https://github.com/marmotz/graphene-term/commit/c8b4b8397b0a2bd7d3275bdf37e1c0b76a9cdee2))
- **selection:** surlignage des cellules sélectionnées dans l'image ([56bed15](https://github.com/marmotz/graphene-term/commit/56bed1553f8df1037ae2a52c12825575af56dc5c))
- **selection:** ajout des aides de sélection et de la géométrie pixel vers cellule ([99296e1](https://github.com/marmotz/graphene-term/commit/99296e10106250b6ac5143e2d115c018b2aeae1a))
- émulateur de terminal GPU initial ([20b0585](https://github.com/marmotz/graphene-term/commit/20b0585f3ad1c4b6ca0bd9ab25827d9654a43d94))

</details>
