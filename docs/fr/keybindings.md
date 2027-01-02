[English](../en/keybindings.md) · [Español](../es/keybindings.md) · [Deutsch](../de/keybindings.md) · [Italiano](../it/keybindings.md)

# Raccourcis clavier

Chaque action ci-dessous a un raccourci par défaut, et chaque raccourci peut être
modifié. La [palette de commandes](tabs-and-panes.md#palette-de-commandes)
(`Ctrl+Shift+P`) liste toutes les actions avec leur raccourci actuel. Linux utilise `Ctrl`,
macOS utilise `Cmd` : voir [Raccourcis macOS](#raccourcis-macos).

- [Raccourcis par défaut](#raccourcis-par-défaut)
- [Raccourcis macOS](#raccourcis-macos)
- [Champs de texte](#champs-de-texte)
- [Aide-mémoire](#aide-mémoire)
- [Modifier les raccourcis](#modifier-les-raccourcis)
- [Séquences de touches](#séquences-de-touches)
- [Modes](#modes)
- [Aide des touches](#aide-des-touches)
- [Protocoles clavier](#protocoles-clavier)
- [Noms des actions](#noms-des-actions)

Les raccourcis qui ne servent qu'à modifier la ligne de commande sont sur la page
[Éditeur de saisie](input-editor.md) ; les gestes à la souris sont sur la page de
chaque fonctionnalité.

Les touches sont écrites comme dans le fichier de configuration : `Shift` pour Maj,
`PageUp` / `PageDown` pour Page préc. / Page suiv., `Home` / `End` pour Début / Fin,
`Insert` pour Inser, `Escape` pour Échap, `Enter` pour Entrée.

## Raccourcis par défaut

Ce sont les raccourcis de Linux ; macOS a [les siens](#raccourcis-macos).

### Presse-papiers

| Touches                               | Action                                     |
|---------------------------------------|--------------------------------------------|
| `Ctrl+Shift+C`, touche `Copy`         | Copier la sélection dans le presse-papiers |
| `Ctrl+Shift+V`, `Shift+Insert`, touche `Paste` | Coller                            |
| `Ctrl+Shift+Space`                    | Étiqueter les cibles à l'écran ([hints](hints.md)) |
| `Ctrl+Shift+Y`                        | Entrer dans le [mode copie](selection-and-clipboard.md#mode-copie) |

### Défilement et taille de police

| Touches                             | Action                                                                    |
|-------------------------------------|---------------------------------------------------------------------------|
| `Shift+PageUp` / `Shift+PageDown`   | Remonter / descendre d'une page (le dernier bloc cliqué, ou l'historique) |
| `Shift+Home` / `Shift+End`          | Haut / bas de l'historique                                                |
| `Ctrl+=` ou `Ctrl++`                | Agrandir la police du pane actif                                          |
| `Ctrl+-` ou `Ctrl+_`                | Réduire la police du pane actif                                           |
| `Ctrl+0`                            | Remettre le pane actif à la taille de police configurée                   |
| `Ctrl+Shift+0`                      | Remettre tous les panes à la taille de police configurée                  |
| `Ctrl` + molette (`Cmd` sous macOS) | Agrandir / réduire la police du pane sous la souris                       |

Chaque pane a sa propre taille de police. Un split démarre à la taille du pane dont il
vient, un nouvel onglet à la taille configurée.

À l'invite du shell, `Shift+Home` et `Shift+End` sélectionnent plutôt dans la ligne de
commande (voir [Éditeur de saisie](input-editor.md)).

### Blocs de commande

| Touches                                     | Action                                                  |
|---------------------------------------------|---------------------------------------------------------|
| `Ctrl+Shift+PageUp` / `Ctrl+Shift+PageDown` | Sélectionner le bloc de commande précédent / suivant    |
| `Ctrl+Shift+Alt+C`                          | Copier la commande des blocs sélectionnés (ou du dernier) |
| `Ctrl+Shift+Alt+O`                          | Copier la sortie des blocs sélectionnés (ou du dernier)   |
| `Ctrl+Shift+Alt+S`                          | Exporter les blocs sélectionnés (ou le dernier)          |
| `Ctrl+Shift+Z`                              | Replier / déplier les blocs sélectionnés (ou le dernier)  |
| `Ctrl+Shift+M`                            | Marquer le bloc sélectionné (ou le dernier), ou retirer son signet |
| `Ctrl+Shift+J` | Afficher la vue structurée du bloc sélectionné (ou du dernier), ou son texte |
| `Ctrl+Shift+L` | Filtrer la sortie du bloc sélectionné (ou du dernier), ou afficher son texte |
| `Ctrl+Alt+PageUp` / `Ctrl+Alt+PageDown`   | Sélectionner le bloc marqué précédent / suivant |
| Lister les blocs marqués du panneau       | `Ctrl+Alt+B`                                    |
| Rechercher dans l'historique des blocs    | `Ctrl+Alt+F`                                    |
| Panneau privé, onglet privé : ne rien enregistrer dans l'historique des blocs, ou reprendre| `Ctrl+Alt+P`, `Ctrl+Shift+Alt+P`                |
| `Ctrl+Shift+Alt+Z`                          | Replier tous les blocs terminés, ou tous les déplier    |

Voir [Blocs de commande](command-blocks.md).

### Recherche dans l'historique

| Touches                        | Action                                                       |
|--------------------------------|--------------------------------------------------------------|
| `Ctrl+Shift+F`                 | Ouvrir la barre de recherche du pane actif, ou lui redonner le clavier ; dans les paramètres, aller au champ de recherche |
| `Enter` / `Shift+Enter`        | Dans la barre : aller à l'occurrence plus ancienne / plus récente |
| `Escape`                        | Dans la barre : la fermer                                    |

Voir [Rechercher dans l'historique](command-blocks.md#rechercher-dans-lhistorique).

### Panneaux

| Touches                                      | Action                                     |
|----------------------------------------------|--------------------------------------------|
| `Ctrl+Shift+E`                               | Diviser le panneau, nouveau panneau à droite |
| `Ctrl+Shift+O`                               | Diviser le panneau, nouveau panneau en bas |
| `Ctrl+Shift+W`                               | Fermer le panneau                          |
| `Ctrl+Shift+Left` / `Right` / `Up` / `Down`  | Aller au panneau dans cette direction      |
| `Ctrl+Shift+Alt+Left` / `Right`              | Redimensionner le panneau vers la gauche / la droite |
| `Ctrl+Shift+Alt+Up` / `Down`, ou `Ctrl+Shift+Alt+PageUp` / `PageDown` | Redimensionner le panneau vers le haut / le bas |
| `Ctrl+Tab` / `Ctrl+Shift+Tab`              | Panneau suivant / précédent                |
| `Ctrl+Shift+X`                               | Agrandir le panneau à tout l'onglet, ou le réduire |
| `Ctrl+Shift+B`                               | Diffuser la saisie à tous les panneaux de l'onglet, ou arrêter |

Certains bureaux (Cinnamon, par exemple) se réservent `Ctrl+Shift+Alt+Up` / `Down` :
les variantes `PageUp` / `PageDown` font la même chose.

Voir [Onglets et panneaux](tabs-and-panes.md).

### Onglets

| Touches                                 | Action                  |
|-----------------------------------------|-------------------------|
| `Ctrl+Shift+T`                          | Nouvel onglet           |
| `Ctrl+Alt+W`                            | Fermer l'onglet         |
| `Ctrl+PageDown`                         | Onglet suivant          |
| `Ctrl+PageUp`                         | Onglet précédent        |
| `Alt+1` ... `Alt+9`                     | Aller à l'onglet 1 à 9  |

`Alt+1` à `Alt+9` utilisent la rangée des chiffres du clavier quelle que soit la
disposition (en AZERTY aussi, sans `Shift`). `Ctrl+0` et `Ctrl+Shift+0` aussi ; avec
`Ctrl+Shift`, les chiffres du pavé numérique valent ceux de la rangée.

### Application

| Touches         | Action                     |
|-----------------|----------------------------|
| `Ctrl+Shift+N`  | [Nouvelle fenêtre](tabs-and-panes.md#fenêtres) |
| `F11`           | [Plein écran](tabs-and-panes.md#fenêtres), ou retour |
| `Ctrl+Alt+U`    | [Rouvrir l'onglet ou le panneau fermé](tabs-and-panes.md#rouvrir-les-onglets-et-panneaux-fermés) |
| `Ctrl+Shift+P`  | Palette de commandes       |
| `Ctrl+Shift+S`  | [Snippets](snippets.md)    |
| `Ctrl+,`        | Fenêtre des paramètres      |
| `Ctrl+Shift+F1` | [Panneau d'aide](getting-started.md#le-panneau-daide) |
| `Ctrl+Shift+A`  | [Panneau de l'assistant](assistant.md#le-panneau), s'il est activé |
| `Ctrl+Shift+?`  | [Aide-mémoire des raccourcis](#aide-mémoire) |
| `Ctrl+Shift+Q`  | Quitter Graphene           |

Dans la palette de commandes, sur un [hôte SSH](command-blocks.md#hôtes-dans-la-palette-de-commandes),
`Enter` l'ouvre dans un nouvel onglet, `Shift+Enter` dans un panneau à droite et
`Alt+Enter` (`Option+Enter` sur macOS) dans un panneau en dessous.

## Raccourcis macOS

Sous macOS, les raccourcis `Cmd` remplacent ceux avec `Ctrl` : les touches `Ctrl` libérées vont au programme qui tourne dans le terminal. Dans `keybindings.toml`, ils s'écrivent avec `Cmd` (`Cmd+Shift+P`) ; vous pouvez y remettre les raccourcis `Ctrl`. `Cmd` désigne la touche Commande et `Alt` la touche Option. `Copy`, `Paste`, `Shift+Insert` et les touches de défilement sont conservés.

| Touches | Action |
|---|---|
| `Cmd+C`, `Copy` | Copier la sélection dans le presse-papiers |
| `Cmd+V`, `Shift+Insert`, `Paste` | Coller |
| `Cmd+Shift+Space` | Étiqueter les cibles à l'écran ([hints](hints.md)) |
| `Cmd+Shift+Y` | Entrer dans le [mode copie](selection-and-clipboard.md#mode-copie) |
| `Shift+PageUp` / `Shift+PageDown`, `Shift+Home` / `Shift+End` | Défiler d'une page, ou aller en haut / en bas de l'historique |
| `Cmd+=` / `Cmd++`, `Cmd+-` / `Cmd+_` | Agrandir / réduire la police du pane actif |
| `Cmd+0`, `Cmd+Shift+0` | Pane actif / tous les panes à la taille configurée |
| `Cmd+Shift+Up` / `Cmd+Shift+Down` | Sélectionner le bloc de commande précédent / suivant |
| `Cmd+Alt+C`, `Cmd+Alt+O` | Copier la commande / la sortie des blocs |
| `Cmd+Alt+S` | Exporter les blocs |
| `Cmd+Shift+Z`, `Cmd+Alt+Z` | Replier / déplier les blocs, ou tous les blocs terminés |
| `Cmd+Shift+M`, `Cmd+Alt+B` | Marquer un bloc ; lister les blocs marqués |
| `Cmd+Alt+F`, `Cmd+Alt+P`, `Cmd+Shift+Alt+P` | Rechercher dans l'historique des blocs ; panneau privé ; onglet privé |
| `Cmd+Shift+Alt+Up` / `Cmd+Shift+Alt+Down` | Sélectionner le bloc marqué précédent / suivant |
| `Cmd+Shift+J` | Vue structurée d'un bloc, ou son texte |
| `Cmd+Shift+L` | Filtrer la sortie du bloc sélectionné (ou du dernier), ou afficher son texte |
| `Cmd+F` | Rechercher dans l'historique du panneau |
| `Cmd+D`, `Cmd+Shift+D` | Diviser le pane, nouveau pane à droite / en dessous |
| `Cmd+W`, `Cmd+Alt+W` | Fermer le pane / l'onglet |
| `Cmd+Alt+Left` / `Right` / `Up` / `Down` | Donner le focus au pane dans cette direction |
| `Ctrl+Cmd+Left` / `Right` / `Up` / `Down` | Redimensionner le pane vers cette direction |
| `Cmd+]` / `Cmd+[` | Pane suivant / précédent |
| `Cmd+Shift+Enter` | Zoomer le pane sur tout l'onglet, ou revenir |
| `Cmd+Alt+I` | Diffuser la saisie à tous les panes de l'onglet, ou arrêter |
| `Cmd+N` | Nouvelle fenêtre |
| `Ctrl+Cmd+F` | Plein écran, ou retour |
| `Cmd+Shift+T` | Rouvrir l'onglet ou le panneau fermé |
| `Cmd+T` | Nouvel onglet |
| `Cmd+Shift+]` / `Cmd+Shift+[`, `Ctrl+Tab` / `Ctrl+Shift+Tab` | Onglet suivant / précédent |
| `Cmd+1` ... `Cmd+9` | Aller à l'onglet 1 à 9 |
| `Cmd+Shift+P`, `Cmd+Shift+S` | Palette de commandes ; [snippets](snippets.md) |
| `Cmd+,` | Fenêtre des paramètres |
| `Cmd+Shift+F1`, `Cmd+?` | Panneau d'aide ; aide-mémoire des raccourcis |
| `Cmd+Shift+A` | Panneau de l'assistant, s'il est activé |
| `Cmd+Q` | Quitter Graphene |

`Cmd+H` et `Cmd+Alt+H` appartiennent au menu d'application de macOS. L'entrée **Quit** de ce menu ferme la fenêtre comme son bouton de fermeture, avec la même [confirmation](tabs-and-panes.md#fermeture-et-confirmation) ; elle n'affiche pas de raccourci, `Cmd+Q` suivant vos raccourcis. `Cmd+1` à `Cmd+9` et `Cmd+0` utilisent la rangée des chiffres quelle que soit la disposition. Les [champs de texte](#champs-de-texte) et l'[éditeur de saisie](input-editor.md#raccourcis-sous-macos) utilisent les touches d'édition de macOS. À la souris, `Cmd` remplace `Ctrl` : `Cmd` + clic ouvre un lien là où un programme utilise la souris, ajoute ou retire un bloc de la sélection, ou un panneau de la diffusion, et `Cmd` + molette change la taille de police. `Alt` (Option) + glisser sélectionne un rectangle ; un `Alt` + clic sans glisser ne déplace pas le curseur du prompt. `Ctrl` avec la souris n'est plus une commande de Graphene.

À l'écran (palette de commandes, menus, réglages, aide des touches, astuces et
aide-mémoire), Graphene affiche ces raccourcis avec les symboles imprimés sur les claviers
Mac, pour Contrôle, Option, Majuscule et Commande, dans cet ordre et sans `+`, et les
flèches sous forme de signes. Le filtre de l'aide-mémoire accepte les deux formes : les
symboles ou `Cmd+T`. `keybindings.toml` s'écrit toujours avec les noms (`Cmd+Shift+P`),
jamais avec les symboles.

## Champs de texte

Le champ de la [palette de commandes](tabs-and-panes.md#palette-de-commandes), celui de
la boîte qui renomme un onglet, nomme un signet ou enregistre une disposition, celui de la
[barre de recherche](command-blocks.md#rechercher-dans-lhistorique) et les valeurs d'un
[snippet](snippets.md#remplir-les-paramètres) se modifient comme une ligne d'un éditeur. Ces touches ne peuvent pas être changées, sauf les raccourcis de copie et de
collage. Dans la barre de recherche, un raccourci que vous avez lié à l'une de ces touches
l'emporte, et le raccourci de copie copie la sélection du terminal quand rien n'est
sélectionné dans le champ.

- Un clic place le curseur ; il n'y a pas de sélection à la souris.
- `Left` / `Right` déplacent le curseur, par mot avec `Ctrl`. `Home` / `End`, comme
  `PageUp` / `PageDown`, vont au début et à la fin.
- `Shift` avec ces touches sélectionne, et `Ctrl+A` sélectionne tout.
- `Backspace` / `Delete` effacent la sélection ou un caractère, un mot avec `Ctrl`.
- `Ctrl+C`, `Ctrl+X`, `Ctrl+V` et vos raccourcis de copie et de collage (`Ctrl+Shift+C`,
  `Ctrl+Shift+V`) copient, coupent et collent. Sans sélection, copier et couper laissent
  le presse-papiers tel quel.

Sous macOS, les touches d'édition sont celles du système, et les touches `Ctrl` n'ont
pas d'effet particulier :

- `Cmd+A`, `Cmd+C`, `Cmd+X` et `Cmd+V` sélectionnent tout, copient, coupent et collent.
- `Alt` (Option) avec `Left` / `Right` avance par mot, et avec `Backspace` / `Delete`
  efface un mot.
- `Cmd+Left` / `Cmd+Right` et `Cmd+Up` / `Cmd+Down` vont au début et à la fin.
- `Shift` avec ces flèches sélectionne.

## Aide-mémoire

`Ctrl+Shift+?` ouvre le [panneau d'aide](getting-started.md#le-panneau-daide) sur la page
**Raccourcis clavier**, première entrée de son menu, ou le ferme. La page liste chaque
action par groupe avec ses raccourcis tels qu'ils sont réglés, changements de
`keybindings.toml` compris, puis les touches de l'[éditeur de saisie](input-editor.md) à
l'invite et celles de la palette de commandes, qui ne se modifient pas. Une action sans
raccourci l'indique : lancez-la depuis la palette de commandes.

- Les groupes sont repliés à l'ouverture de la page : cliquez sur un en-tête pour le
  déplier ou le replier, ou utilisez **Tout déplier** et **Tout replier**. Un en-tête
  indique le nombre de lignes de son groupe.
- Tapez dans le champ de filtre pour ne garder que les lignes dont le nom ou un raccourci
  contient le texte, sans tenir compte de la casse ni des accents : les groupes qui ont un
  résultat se déplient, les autres restent repliés avec un compte à 0.
- **Modifier** ouvre la section **Clavier** de la fenêtre des paramètres, pour les
  changer.

`Ctrl+Shift+?` s'écrit `Ctrl+?` dans `keybindings.toml` et dans la palette de commandes :
`Shift` sert à taper `?` (`Shift+/` en QWERTY, `Shift+,` en AZERTY).

Sous macOS, l'aide-mémoire s'ouvre avec `Cmd+?`.

## Modifier les raccourcis

Utilisez la section **Clavier** de la fenêtre des paramètres (`Ctrl+,`) :
cliquez sur **+** après les raccourcis d'une action tapez ses touches puis `Entrée` pour
l'ajouter, ou supprimez-en un : une touche donne un raccourci, plusieurs une
[séquence](#séquences-de-touches), `Échap` annule. Une séquence qui finit par `Entrée` ne
peut s'écrire que dans le fichier. Un raccourci déjà utilisé propose de le remplacer ; un
raccourci qui lancerait une action et commencerait aussi une séquence ne peut qu'être
annulé. Les actions sont rangées par groupe (Onglets, Panneaux,
Presse-papiers, Blocs, Défilement et recherche, Police, Application), chaque groupe
replié à l'ouverture de la section : cliquez sur son en-tête pour le déplier ou le
replier, ou utilisez **Tout déplier** et **Tout replier** à droite de la barre de filtre.
Un en-tête indique le nombre d'actions de son groupe. Tapez dans le champ au-dessus de
la liste pour ne garder que les actions dont le nom contient le texte, ou cliquez sur
**Rechercher un raccourci** puis appuyez sur un raccourci pour voir les actions qui
l'utilisent : les groupes qui ont un résultat se déplient, les autres restent repliés
avec (0), et effacer le filtre rend les groupes dépliés avant. Ou modifiez
`keybindings.toml`, situé à côté du [fichier de
configuration](configuration.md#emplacement-des-fichiers) :

```toml
[keybindings]
"Ctrl+Alt+T" = "new_tab"        # adds a shortcut; Ctrl+Shift+T still works
"Ctrl+Shift+W" = "none"         # removes a default shortcut
"F12" = "toggle_zoom"
```

Dans cet exemple, la première ligne ajoute un raccourci (`Ctrl+Shift+T` fonctionne
toujours), la deuxième supprime un raccourci par défaut.

Le fichier a le même format que `config.toml`, avec un en-tête `[keybindings]`.
Graphene le crée au premier lancement, avec les valeurs par défaut documentées en
commentaires. Les modifications enregistrées s'appliquent aux fenêtres ouvertes sans
redémarrer. Les raccourcis qui se trouvaient dans la section `[keybindings]` de
`config.toml` sont déplacés automatiquement vers `keybindings.toml` au démarrage ; les
entrées déjà présentes dans `keybindings.toml` l'emportent sur celles déplacées.

- Chaque ligne associe **un raccourci** à **une action**. Vos lignes s'ajoutent aux
  raccourcis par défaut : un raccourci par défaut reste actif sauf si vous l'associez à
  autre chose ou à `"none"`.
- `"none"` supprime un raccourci : la touche part vers le programme qui tourne dans le
  terminal, comme si Graphene n'avait aucun raccourci pour elle. Servez-vous-en pour
  rendre une touche à votre shell ou à une application.
- Une action peut avoir plusieurs raccourcis.
- Un raccourci ou un nom d'action invalide est signalé dans le bandeau d'erreur et
  ignoré.

Les layouts et les profils ont aussi leurs entrées dans la palette et leurs raccourcis :
voir [Profils et layouts](profiles-and-layouts.md#raccourcis-palette-et-menu).

### Écrire un raccourci

Un raccourci est composé de zéro, un ou plusieurs modificateurs reliés par `+`, puis
d'une touche :

- **Modificateurs** : `Ctrl`, `Shift`, `Alt`, `Super` (`Cmd` en est un autre nom : la touche Commande sous macOS).
- **Touche** : un caractère (`T`, `5`, `,`, `+`), ou un nom de touche :
  `Left`, `Right`, `Up`, `Down`, `PageUp`, `PageDown`, `Home`, `End`, `Insert`,
  `Delete`, `Backspace`, `Tab`, `Enter`, `Escape`, `Space`, `F1` à `F24`, `Copy`,
  `Paste`, `Cut`, `ContextMenu`, `PrintScreen`, `Pause`, `ScrollLock`.

Règles :

- Les noms ne tiennent pas compte de la casse, et les lettres correspondent aux deux
  casses : `"Ctrl+Shift+t"` équivaut à `Ctrl+Shift+T`.
- Pour un caractère autre qu'une lettre, `Shift` est ignoré, car votre disposition de
  clavier l'utilise déjà pour taper ce caractère : écrivez `"Ctrl++"`, pas
  `"Ctrl+Shift+="`.
- `Alt` ou `Cmd` (`Super`) + un chiffre correspond à la rangée des chiffres quelle que soit la disposition
  du clavier.
- Avec une disposition sans lettres latines (cyrillique, grec...), un raccourci avec
  une lettre correspond à la touche où se trouve cette lettre sur un clavier américain.

## Séquences de touches

Un raccourci peut aussi être une **séquence** : plusieurs raccourcis tapés l'un après l'autre, écrits séparés par une espace.

```toml
[keybindings]
"Ctrl+A V" = "split_right"         # Ctrl+A, puis V
"Ctrl+A R" = "switch_mode:resize"  # entre dans un mode
"Ctrl+Shift+T" = "none"            # libère la touche pour commencer une séquence
"Ctrl+Shift+T X" = "close_tab"
```

- Pendant la saisie d'une séquence, ses touches n'atteignent pas le programme. Une touche
  qui ne la continue pas l'annule et est ignorée, comme `Escape`. Une touche de
  modification seule ne change rien.
- Une séquence laissée inachevée est abandonnée après cinq secondes : ce délai se règle
  avec [`[keyboard] sequence_timeout_ms`](configuration.md), `0` attend indéfiniment.
- Un raccourci ne peut pas à la fois lancer une action et commencer une séquence : pour
  faire de `Ctrl+Shift+T` un préfixe, mettez-le d'abord à `"none"`. Une entrée en conflit
  est signalée et ignorée.
- Une séquence l'emporte sur l'éditeur de saisie et la barre de recherche. `Escape` ne
  peut pas faire partie d'une séquence, et l'espace s'écrit `Space`.
- Les touches d'une séquence ne sont jamais [diffusées](tabs-and-panes.md#diffusion).

## Modes

Un **mode** remplace les raccourcis par des touches simples jusqu'à ce que vous en sortiez, pour redimensionner ou vous déplacer plusieurs fois sans répéter de préfixe. On y entre avec `switch_mode:<nom>`, lié à un raccourci ou à une séquence. Seul le mode `copy` est lié par défaut, à `Ctrl+Shift+Y`.

| Mode | Touches |
|---|---|
| `resize` | Flèches ou `H` `J` `K` `L` : redimensionner le panneau ; `=` : égaliser ; `Enter` : sortir |
| `panes` | Flèches ou `H` `J` `K` `L` : donner le focus ; `V` / `S` : diviser à droite / en bas ; `X` : fermer ; `Z` : zoom ; `Tab` : panneau suivant ; `R` : mode de redimensionnement ; `Enter` : sortir |
| `tabs` | `Left` `Right` ou `H` `L` : précédent / suivant ; `Shift+Left` / `Shift+Right` : déplacer ; `T` : nouveau ; `W` : fermer ; `N` : renommer et sortir ; `1` à `9` : aller à l'onglet et sortir ; `Enter` : sortir |
| `scroll` | Flèches ou `K` `J` : une ligne ; `PageUp` `PageDown` : une page ; `Home` `End` : début / fin ; `[` `]` : bloc précédent / suivant ; `Enter` : sortir |
| `copy` | Flèches ou `H` `J` `K` `L`, `W` `B` `E`, `0` `$` `^`, `Home` `End`, `PageUp` `PageDown`, `G` `Shift+G` : déplacer le curseur du [mode copie](selection-and-clipboard.md#mode-copie) ; `[`, `]` : sauter au bloc précédent ou suivant ; `Z` : le replier ou le déplier ; `/`, `Ctrl+Shift+F` : rechercher, pour aller à un résultat ; `V`, `Shift+V`, `Ctrl+V`, `Shift` + flèches : sélectionner ; `Y`, `Enter` : copier et sortir |

La section **Clavier** de la fenêtre des paramètres liste les modes sous les raccourcis.
Dépliez un mode pour ajouter une touche (**+**, ou **Ajouter une touche pour…** pour ce
qu'il n'exécute pas encore), en retirer une (**×**) ou cocher **Quitter ensuite**.
**Nouveau mode** crée le vôtre, que vous pouvez **Renommer** (les entrées `switch_mode:`
suivent) ou **Supprimer** (les raccourcis et les touches qui y entrent sont retirés).
**Rétablir** rend ses touches à un mode intégré modifié.
Le champ en haut de la liste **Ajouter une touche pour…** la filtre par nom.
La première ligne d’un mode déplié contient les raccourcis et les séquences qui y font entrer : **+** en ajoute un.

Vous pouvez aussi les modifier, ou déclarer les vôtres, dans `keybindings.toml` :

```toml
[modes.resize]
"Q" = "exit_mode"                  # ajoute une touche à un mode intégré

[modes.git]                        # votre propre mode
"S" = "split_down, exit"           # exécute, puis sort du mode
"R" = "switch_mode:resize"         # remplace le mode actif
```

- Un nom de mode s'écrit avec des lettres sans accent, des chiffres et `_`. Un mode ne prend que
  des raccourcis simples, jamais de séquences.
- `"none"` retire une touche d'un mode intégré.
- `Escape` sort toujours du mode. Une touche sans liaison ne fait rien et n'atteint pas le
  programme.
- Le mode reste quand vous changez de panneau. Il est quitté quand la fenêtre perd le
  clavier, qu'un dialogue, un menu, ou la palette s'ouvre, ou
  qu'un rechargement le supprime.

## Aide des touches

Pendant la saisie d'une séquence ou dans un mode, un badge en bas à droite des panneaux
affiche les touches tapées ou le nom du mode. Après une demi-seconde, une liste en bas
montre les touches qui peuvent suivre et ce qu'elles lancent. Le délai se règle avec
[`[keyboard] key_hints_delay_ms`](configuration.md) ; `0` affiche la liste aussitôt.

## Protocoles clavier

Certains programmes demandent au terminal un encodage du clavier plus riche, qui
distingue des touches que l'encodage classique confond (`Tab` et `Ctrl+I`, `Enter` et
`Ctrl+M`, `Escape` et `Ctrl+[`, `Ctrl+Shift` + une lettre) et peut signaler le
relâchement des touches. Graphene supporte les deux protocoles en usage :

- le **protocole clavier de kitty**, avec toutes ses options, demandé par Neovim, Helix,
  Kakoune et fish 4 ;
- le mode **modifyOtherKeys** d'xterm, niveaux 1 et 2, demandé par Vim et Emacs.

Il n'y a rien à régler : un protocole n'est actif que pendant que le programme qui l'a
demandé tourne, et les autres programmes reçoivent l'encodage classique. Quand un
programme active les deux, le protocole de kitty l'emporte. Avec la
[diffusion](tabs-and-panes.md#diffusion), chaque panneau reçoit la touche dans le
protocole demandé par son propre programme.

Ce que Graphene garde pour lui :

- **Les raccourcis de Graphene** restent à Graphene, même dans un programme qui a activé
  un protocole. Pour donner une touche au programme, retirez le raccourci avec `"none"`
  (voir [Modifier les raccourcis](#modifier-les-raccourcis)).
- **À l'invite**, l'[éditeur de saisie](input-editor.md) garde ses touches même quand le
  shell (fish 4) a activé le protocole de kitty. Seules les touches qu'il transmet au
  shell sont encodées dans le protocole.
- **Les relâchements** ne sont envoyés qu'à un programme qui les a demandés, et seulement
  pour les touches dont l'appui est allé à ce programme, au panneau qui a reçu l'appui.
  Une touche prise par Graphene n'envoie pas de relâchement, pas plus qu'une touche
  encore enfoncée quand la fenêtre perd le clavier.

L'état de `Caps Lock` et `Num Lock` n'est pas transmis aux programmes.

## Noms des actions

| Action                                   | Effet                                             |
|------------------------------------------|---------------------------------------------------|
| `copy`                                   | Copier la sélection dans le presse-papiers        |
| `paste`                                  | Coller depuis le presse-papiers                   |
| `hints`                                  | Étiqueter les cibles à l'écran                    |
| `copy_mode`                              | Entrer dans le mode copie |
| `copy_left`, `copy_right`, `copy_up`, `copy_down`, `copy_word_next`, `copy_word_previous`, `copy_word_end`, `copy_line_start`, `copy_line_end`, `copy_first_non_blank`, `copy_page_up`, `copy_page_down`, `copy_block_start`, `copy_block_end` | Déplacer le curseur du mode copie (dans le mode `copy`) |
| `copy_select`, `copy_select_lines`, `copy_select_block` | Commencer ou abandonner une sélection de caractères, de lignes ou d'un rectangle dans le mode copie |
| `copy_extend_left`, `copy_extend_right`, `copy_extend_up`, `copy_extend_down` | Déplacer le curseur du mode copie en sélectionnant |
| `create_trigger`                         | Ouvrir l'éditeur de trigger sur le texte sélectionné (aucun raccourci par défaut) |
| `scroll_page_up`, `scroll_page_down`     | Défiler d'une page                                |
| `scroll_line_up`, `scroll_line_down`     | Défiler d'une ligne |
| `scroll_to_top`, `scroll_to_bottom`      | Haut / bas de l'historique                        |
| `font_size_increase`, `font_size_decrease`, `font_size_reset`, `font_size_reset_all` | Taille de police |
| `previous_block`, `next_block`           | Sélectionner le bloc de commande précédent / suivant |
| `select_all_blocks`, `clear_block_selection` | Sélectionner tous les blocs / les désélectionner (sans raccourci par défaut) |
| `rerun_block`                            | Relancer la commande d'un bloc (sans raccourci par défaut) |
| `ssh_reconnect`                          | Reconnecter une connexion SSH coupée (sans raccourci par défaut) |
| `watch_block`, `stop_watch`              | Relancer un bloc à chaque changement de fichier / arrêter (sans raccourci par défaut) |
| `copy_command`, `copy_output`            | Copier la commande / la sortie d'un bloc          |
| `export_block`                           | Ouvrir la fenêtre d'export                       |
| `compare_blocks`                         | Comparer les sorties des deux blocs sélectionnés (pas de raccourci par défaut) |
| `compare_previous`                       | Comparer un bloc à l'exécution précédente de sa commande (pas de raccourci par défaut) |
| `mark_for_compare`, `compare_with_marked` | Marquer un bloc / comparer un autre avec lui (pas de raccourci par défaut) |
| `toggle_fold`, `toggle_fold_all`         | Replier un bloc / tous les blocs                  |
| `toggle_structured_view` | Afficher la sortie d'un bloc en données structurées, ou en texte |
| `toggle_filter` | Filtrer la sortie d'un bloc, ou l'afficher en texte |
| `toggle_bookmark`, `previous_bookmark`, `next_bookmark` | Marquer un bloc / aller de signet en signet |
| `name_bookmark` | Nommer un signet (aucun raccourci par défaut) |
| `open_search`                            | Ouvrir la barre de recherche dans l'historique    |
| `open_history`                           | Rechercher dans l’[historique des blocs](command-blocks.md#fenêtre-de-lhistorique) |
| `split_right`, `split_down`              | Diviser le panneau                                |
| `close_pane`                             | Fermer le panneau                                 |
| `focus_pane_left`, `focus_pane_right`, `focus_pane_up`, `focus_pane_down` | Aller à un panneau voisin |
| `resize_pane_left`, `resize_pane_right`, `resize_pane_up`, `resize_pane_down` | Redimensionner le panneau |
| `next_pane`, `previous_pane`             | Parcourir les panneaux de l'onglet                |
| `toggle_zoom`                            | Agrandir le panneau, ou le réduire                |
| `toggle_broadcast_all`                   | Diffuser la saisie à tous les panneaux de l'onglet, ou arrêter |
| `toggle_pane_private`                    | Ne rien enregistrer du panneau dans l'historique des blocs, ou arrêter |
| `toggle_tab_private`                     | Ne rien enregistrer de l'onglet dans l'historique des blocs, ou arrêter |
| `equalise_panes`                         | Donner la même taille à tous les panneaux de l'onglet (pas de raccourci par défaut) |
| `detach_pane`                            | Déplacer le panneau dans un nouvel onglet (pas de raccourci par défaut) |
| `move_tab_to_new_window`                 | Déplacer l'onglet vers une nouvelle fenêtre (sans raccourci par défaut) |
| `move_tab_to_window`                     | Déplacer l'onglet vers une autre fenêtre (sans raccourci par défaut) |
| `new_window`                             | Ouvrir une autre fenêtre dans le dossier du panneau actif |
| `toggle_fullscreen`                      | Remplir l'écran avec la fenêtre, ou revenir       |
| `toggle_presentation_mode`               | Activer ou désactiver le [mode présentation](tabs-and-panes.md#mode-présentation) (aucun raccourci par défaut) |
| `reopen_closed`                          | Rouvrir le dernier onglet ou panneau fermé |
| `new_tab`, `close_tab`                   | Ouvrir / fermer un onglet                         |
| `rename_tab`                             | Renommer l'onglet (pas de raccourci par défaut)   |
| `tab_color_red`, `tab_color_green`, `tab_color_yellow`, `tab_color_blue`, `tab_color_magenta`, `tab_color_cyan` | Colorer l'onglet actif (pas de raccourci par défaut) |
| `tab_color_custom`                       | Demander une couleur `#rrggbb` pour l'onglet actif (pas de raccourci par défaut) |
| `tab_color_default`                      | Retirer la couleur de l'onglet actif (pas de raccourci par défaut) |
| `tab_icon_shell`, `tab_icon_editor`, `tab_icon_ssh`, `tab_icon_docker`, `tab_icon_kubernetes`, `tab_icon_git`, `tab_icon_python`, `tab_icon_rust`, `tab_icon_javascript`, `tab_icon_java`, `tab_icon_database`, `tab_icon_build`, `tab_icon_packages`, `tab_icon_files`, `tab_icon_pager`, `tab_icon_monitor`, `tab_icon_network`, `tab_icon_assistant`, `tab_icon_program` | Donner une icône à l'onglet actif (pas de raccourci par défaut) |
| `tab_icon_automatic`                     | Revenir à l'icône du programme (pas de raccourci par défaut) |
| `new_tab_group`                          | Mettre l'onglet actif dans un nouveau groupe (pas de raccourci par défaut) |
| `remove_tab_from_group`                  | Sortir l'onglet actif de son groupe (pas de raccourci par défaut) |
| `rename_tab_group`                       | Renommer le groupe de l'onglet actif (pas de raccourci par défaut) |
| `collapse_tab_group`                     | Replier le groupe de l'onglet actif (pas de raccourci par défaut) |
| `ungroup_tabs`                           | Dissoudre le groupe de l'onglet actif (pas de raccourci par défaut) |
| `tab_group_color_red`, `tab_group_color_green`, `tab_group_color_yellow`, `tab_group_color_blue`, `tab_group_color_magenta`, `tab_group_color_cyan` | Colorer le groupe de l'onglet actif (pas de raccourci par défaut) |
| `tab_group_color_custom`                 | Demander une couleur `#rrggbb` du groupe de l'onglet actif (pas de raccourci par défaut) |
| `next_tab`, `previous_tab`               | Parcourir les onglets                             |
| `move_tab_left`, `move_tab_right`        | Déplacer l'onglet d'un cran, ou le sortir d'un groupe ou l'y faire entrer ; sans effet au bord (aucun raccourci par défaut) |
| `go_to_tab_1` ... `go_to_tab_255`        | Aller à un onglet par son numéro                  |
| `command_palette`                        | Ouvrir la palette de commandes                    |
| `open_settings`                          | Ouvrir la fenêtre des paramètres                  |
| `toggle_help`                            | Ouvrir ou fermer le panneau d'aide                |
| `toggle_assistant`                       | Ouvrir ou fermer l'assistant, s'il est activé     |
| `assistant_explain`                      | Demander à l'assistant d'expliquer un bloc ou la sélection |
| `assistant_fix`                          | Demander à l'assistant de corriger une commande en échec |
| `assistant_suggest`                      | Demander une commande à l'assistant               |
| `show_shortcuts`                         | Ouvrir ou fermer l'aide-mémoire des raccourcis    |
| `show_welcome`                           | Ouvrir le panneau d'aide sur la page d'accueil |
| `show_onboarding`                        | Ouvrir la fenêtre des premiers pas             |
| `changelog`                              | Ouvrir le panneau d'aide sur le journal des versions, tout l'historique (sans raccourci par défaut) |
| `restart`                                | Redémarrer Graphene en gardant les programmes (pas de raccourci par défaut) |
| `quit`                                   | Quitter Graphene                                  |
| `quit_quick_terminal`                    | Quitter le quick terminal, depuis sa propre fenêtre seulement (pas de raccourci par défaut) |
| `open_layout:<name>` | Ouvrir le layout `<nom>` dans de nouveaux onglets |
| `new_tab_profile:<name>` | Ouvrir un onglet avec le profil `<nom>` |
| `split_right_profile:<name>`, `split_down_profile:<name>` | Scinder le panneau, le nouveau avec le profil `<nom>` |
| `save_layout` | Enregistrer la fenêtre comme layout |
| `none`                                   | Supprimer le raccourci                            |
