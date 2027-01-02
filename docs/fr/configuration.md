[English](../en/configuration.md) · [Español](../es/configuration.md) · [Deutsch](../de/configuration.md) · [Italiano](../it/configuration.md)

# Configuration

Graphene fonctionne sans aucune configuration. Pour la modifier, utilisez la
[fenêtre des paramètres](#fenêtre-des-paramètres) (`Ctrl+,`) ou modifiez le fichier de
configuration à la main : les deux écrivent le même fichier, et chaque changement
s'applique aussitôt à la fenêtre ouverte.

Les raccourcis de l'application cités sur cette page sont ceux de Linux. Sous macOS ils utilisent `Cmd` : voir [Raccourcis macOS](keybindings.md#raccourcis-macos).

- [Emplacement des fichiers](#emplacement-des-fichiers)
- [Le fichier de configuration](#le-fichier-de-configuration)
- [Rechargement à chaud et erreurs](#rechargement-à-chaud-et-erreurs)
- [Fenêtre des paramètres](#fenêtre-des-paramètres)
- [Retirer les paramètres inconnus](#retirer-les-paramètres-inconnus)
- [Liste des paramètres](#liste-des-paramètres)
- [Recherche de mises à jour](#recherche-de-mises-à-jour)
- [Redémarrer après une mise à jour](#redémarrer-après-une-mise-à-jour)
- [État enregistré](#état-enregistré)
- [Journaux](#journaux)

## Emplacement des fichiers

| Système | Fichier de configuration                                   | Fichier des raccourcis clavier                                |
|---------|------------------------------------------------------------|---------------------------------------------------------------|
| Linux   | `~/.config/graphene/config.toml`                           | `~/.config/graphene/keybindings.toml`                         |
| macOS   | `~/Library/Application Support/graphene/config.toml`       | `~/Library/Application Support/graphene/keybindings.toml`     |

Si `XDG_CONFIG_HOME` est défini, `$XDG_CONFIG_HOME/graphene/config.toml` et
`$XDG_CONFIG_HOME/graphene/keybindings.toml` sont utilisés à la place, sur les deux
systèmes. Vos propres [thèmes](themes.md#thèmes-personnalisés) vont dans un dossier
`themes` à côté de `config.toml`.

`triggers.toml`, dans le même dossier, contient vos [triggers](triggers.md) ; Graphene ne le
crée pas.

## Le fichier de configuration

Le fichier est au format [TOML](https://toml.io). Graphene le crée au premier
lancement, avec chaque paramètre en commentaire et à sa valeur par défaut, chacun
accompagné d'une courte explication (en anglais) :

```toml
# [font]
## Size in points, from 6 to 72.
# size = 14.0
```

Pour changer un paramètre, retirez le `#` devant lui et devant l'en-tête de sa section,
puis changez la valeur :

```toml
[font]
size = 12.0
```

Quand une nouvelle version de Graphene ajoute des paramètres, elle les ajoute en
commentaire à votre fichier existant au démarrage. Vos valeurs, vos commentaires et les
paramètres qu'elle ne connaît pas sont conservés tels quels.

## Rechargement à chaud et erreurs

Les modifications enregistrées de `config.toml`, de `keybindings.toml`, de `triggers.toml` et de vos
fichiers de thème s'appliquent aux fenêtres ouvertes sans redémarrer, à quelques
exceptions près :

- un pane dont la police a été zoomée avec `Ctrl+=` / `Ctrl+-` garde son écart avec
  la nouvelle valeur de `font.size` ;
- `window.width`, `window.height` et `window.startup_mode` ne concernent que les
  fenêtres ouvertes ensuite.

Ces fichiers peuvent être des liens symboliques, vers un dépôt de dotfiles par
exemple : Graphene écrit dans la cible du lien, qui reste un lien, et recharge le fichier
quand la cible change. Il en va de même des fichiers de thème, de shader, de profil, de
layout et de snippets.

Une erreur dans le fichier n'arrête pas Graphene. Un bandeau en haut de la fenêtre
décrit chaque problème (cliquez dessus pour le masquer ; voir plus bas quand les seuls
problèmes sont des paramètres inconnus) :

- un paramètre dont la valeur est invalide garde sa valeur par défaut, ou sa valeur
  précédente lors d'un rechargement ;
- un nombre hors limites est ramené dans les limites ;
- un paramètre inconnu est ignoré ;
- une erreur de syntaxe TOML fait ignorer tout le fichier jusqu'à sa correction.

Quand les seuls problèmes sont des paramètres inconnus, le bandeau prend à la place les
couleurs neutres de la palette de commandes : il dit que le paramètre est ignoré, et
propose **Voir**, qui ouvre la [fenêtre des paramètres](#fenêtre-des-paramètres) où vous
pouvez [le supprimer](#retirer-les-paramètres-inconnus), et **×**, qui masque le bandeau.
Un clic ailleurs sur le bandeau ne fait rien. Il revient à chaque lancement tant que le
paramètre reste dans son fichier. Un paramètre inconnu dans un fichier de layout garde le
bandeau d'erreur.

Le bandeau et la fenêtre des paramètres écrivent ces erreurs dans la langue de l'interface
(`language`). Le détail d'une erreur de syntaxe TOML et le texte d'une erreur du système
(un fichier illisible ou impossible à écrire) restent en anglais, après un préfixe
traduit.

## Fenêtre des paramètres

Les paramètres ont leur propre fenêtre, à placer à côté du terminal ou sur un autre écran.
Ouvrez-la avec `Ctrl+,`, l'icône de réglages au début de la barre d'onglets,
**Paramètres** dans la [palette de commandes](tabs-and-panes.md#palette-de-commandes) ou
dans le menu du clic droit. Chaque changement est écrit aussitôt dans `config.toml`, ou
dans `keybindings.toml` pour les raccourcis clavier, en conservant les commentaires des
fichiers, puis appliqué comme une modification à la main : toutes les fenêtres de
terminal le montrent pendant que les paramètres restent ouverts.

Il y a une seule fenêtre des paramètres pour toutes les fenêtres de terminal : rouvrir les
paramètres la remet au premier plan. Elle rouvre à sa dernière taille et à sa dernière
position (sous Wayland, la taille seulement). Elle se ferme avec `Échap`, le raccourci qui
ferme un onglet ou son bouton de fermeture, et avec votre dernière fenêtre de terminal
visible : une fenêtre réduite compte, un [quick terminal](quick-terminal.md) masqué non.
La fermer oublie la section, la recherche et ce qui était déplié : elle rouvre sur la
section **Thème**.

Ce qui a besoin d'un terminal va à celui que vous avez utilisé en dernier : le layout
enregistré depuis les paramètres (la confirmation de remplacement s'y affiche), le panneau
d'aide ouvert par **En savoir plus**, l'aperçu en direct d'un trigger et les dossiers de
projet des snippets. Les couleurs en cours de choix et le thème choisi s'affichent dans
toutes les fenêtres de terminal.

Les autres raccourcis du terminal n'ont pas d'effet dans cette fenêtre. Tant qu'un champ
de texte a le clavier, les touches qui saisissent ou modifient son texte lui restent, même
si elles sont le raccourci qui ferme un onglet : les touches sans `Ctrl`, `Alt` ni `Super`
hors touches de fonction, `Ctrl` ou `Super` avec `A`, `C`, `X`, `V`, `Z` ou `Y`, et
`Ctrl`, `Alt` ou `Super` avec les flèches, `Home`, `End`, `Retour arrière` ou `Suppr`.
Pendant la capture d'un raccourci, toutes les touches vont à la capture.

La barre latérale présente les sections par groupes :

| Groupe | Sections |
|---|---|
| Apparence | **Thème**, **Police**, **Curseur**, **Effets**, **Fenêtre**, **Onglets**, **Présentation** |
| Terminal | **Historique**, **Blocs**, **Historique des blocs**, **Sélection**, **Liens**, **Hints**, **Secrets**, **Notifications** |
| Clavier et automatisation | **Clavier**, **Snippets**, **Triggers**, **Quick terminal** |
| Sessions | **Profils**, **Layouts**, **SSH** |
| Application | **Langue**, **Mises à jour**, **Aide** |

Le champ au-dessus des sections cherche dans les paramètres : tapez une partie du nom d'une
section ou d'un groupe, du titre d'un cadre, du libellé ou de la ligne courte d'un
paramètre, ou de sa clé dans le fichier (`font.size`), sans tenir compte de la casse ni des
accents. La barre latérale ne présente alors que les sections qui la contiennent, et la
première s'ouvre si la section affichée n'en fait pas partie. Ce qui est trouvé est surligné
dans la page, qui défile jusqu'à la première correspondance ; le libellé entier est surligné
quand seule la clé du paramètre contient le texte. Les autres paramètres restent en place.
Le champ a le clavier à l'ouverture de la fenêtre, et `Ctrl+Shift+F` le lui redonne. La croix
du champ ou `Échap` efface la recherche ; une fois le champ vide, `Échap` ferme la fenêtre.

**Modifiés seulement**, sous le champ de recherche, réduit la fenêtre aux paramètres dont la
valeur diffère du défaut. La barre latérale ne liste que les sections qui en contiennent un,
et une page n'affiche que ces paramètres : ni listes, ni éditeur de thème, ni raccourcis.
Avec une recherche en plus, seuls restent les paramètres modifiés qu'elle trouve. Un
paramètre rétabli pendant que le filtre est actif quitte la page. Quand aucun n'est modifié,
la page le dit.

La recherche couvre aussi la section **Clavier** : les noms des actions, de leurs groupes et
des [modes](keybindings.md#modes), les touches des modes et ce qu'elles lancent, mais pas
les raccourcis des actions. Quand elle trouve des actions, la liste des raccourcis ne garde
qu'elles, comme si vous aviez tapé le texte dans son filtre ; les modes trouvés se déplient.
Effacer la recherche rend le filtre ainsi que les groupes et les modes dépliés avant.

Elle trouve aussi les noms de vos profils, layouts, snippets et triggers, mais pas leur contenu
(commandes, motifs), ainsi que les textes de l'éditeur de thème, avec le nom de chaque couleur,
des triggers prêts à l'emploi, des règles d'ouverture, des motifs de hints, des hôtes SSH et
des règles de profil. Dès que vous avez un profil ou un layout, les libellés de ses champs
(**Commande**, **Variables d’environnement**...) sont trouvés aussi. Un snippet trouvé
s'affiche dans son emplacement, ses dossiers ouverts ; effacer la recherche rend l'emplacement
et les dossiers repliés avant.

- Les paramètres sont présentés dans des cadres. **Fenêtre**, **Curseur**,
  **Notifications** et **Quick terminal** en ont plusieurs, avec des titres, tout comme
  **Sélection**.
- L'effet du curseur est aussi dans **Curseur**, l'effet de fenêtre et sa zone aussi
  dans **Fenêtre** : ce sont les mêmes paramètres que dans **Effets**.
- Sous chaque paramètre, une ligne courte dit ce qu'il fait et donne sa valeur par
  défaut. **En savoir plus** ouvre le [panneau d'aide](getting-started.md#le-panneau-daide)
  du dernier terminal utilisé, sur le paramètre dans la [liste](#liste-des-paramètres) plus bas.
- **Clavier** : les paramètres du clavier, puis, sous **Raccourcis clavier**, chaque
  action avec ses raccourcis. Cliquez sur **+**
  après les raccourcis d'une action puis appuyez sur le nouveau pour l'ajouter (`Échap`
  annule), ou supprimez-en un.
- **Profils** : le profil par défaut, la liste des profils avec leurs champs et les règles
  qui les changent. Voir [Modifier dans les réglages](profiles-and-layouts.md#modifier-dans-les-réglages).
- **Layouts** : le layout par défaut, la liste des layouts et un aperçu où modifier leurs
  onglets et panneaux. Voir [Modifier les layouts dans les réglages](profiles-and-layouts.md#modifier-les-layouts-dans-les-réglages).
- **Triggers** : les [triggers](triggers.md#dans-les-paramètres) prêts à l'emploi à activer, et les
  vôtres, à ajouter, modifier avec un aperçu en direct, activer,
  désactiver ou supprimer.
- **Snippets** : l'interrupteur des dossiers de projet, les dossiers que vous ajoutez et un
  éditeur des fichiers de snippets. Voir [Modifier les snippets](snippets.md#modifier-les-snippets).
- Un paramètre dont la valeur diffère du défaut porte un point devant son libellé et, après
  son contrôle, un bouton **Rétablir la valeur par défaut**, dont l'infobulle nomme ce
  défaut. Le bouton retire la clé du fichier, en gardant les commentaires autour d'elle : le
  paramètre suit alors les valeurs par défaut des versions suivantes. Une clé écrite avec la
  valeur par défaut n'est pas marquée. **Suivre l'apparence du système** retire à la fois
  le thème clair et le thème sombre. Un paramètre grisé parce qu'il ne s'applique pas ne peut
  être rétabli que lorsqu'il s'applique. Les listes (règles d'ouverture, motifs des hints,
  triggers, hôtes SSH) n'ont pas de marque, et les raccourcis clavier gardent leur propre
  bouton **Rétablir**.
- Quand une section contient des paramètres modifiés, un bouton **Rétablir la section…**, à
  droite de son titre, les rétablit tous, après une confirmation qui les nomme. Les
  paramètres masqués à ce moment sont rétablis aussi, et **Effets** couvre aussi les effets
  affichés dans **Curseur** et **Fenêtre**. Les listes, vos fichiers de thème et les
  raccourcis clavier restent tels quels.
- Les nombres s'affichent au format de la langue de l'interface (`1,280` en anglais,
  `1 280` en français). Saisissez-les avec son séparateur décimal ou un point ; les
  séparateurs de milliers sont ignorés, et le fichier garde toujours le point.
- Les listes affichent leurs valeurs par leur nom dans la langue de l'interface
  (**Barre** pour `beam`, **Tous les 2 jours** pour `2d`) ; le fichier garde la valeur.
  Les langues sont nommées dans leur propre langue (**English (UK)**), quelle que soit
  la langue de l'interface.
- Les problèmes du fichier s'affichent sous le paramètre concerné ; les paramètres
  inconnus sont listés en haut, chacun avec son fichier, sa ligne et un bouton
  **Supprimer** (voir [Retirer les paramètres inconnus](#retirer-les-paramètres-inconnus)).
- Tant qu'un fichier contient une erreur de syntaxe, la fenêtre l'affiche et verrouille
  ce qui en dépend (la liste des raccourcis clavier pour `keybindings.toml`, les autres
  paramètres, ceux de la section **Clavier** compris, pour `config.toml`) jusqu'à ce que vous corrigiez le fichier à la main.

## Retirer les paramètres inconnus

Les paramètres que Graphene ne connaît pas (une faute de frappe, ou un paramètre d'une
ancienne version) sont ignorés et conservés dans le fichier jusqu'à ce que vous les
retiriez.

La [fenêtre des paramètres](#fenêtre-des-paramètres) liste ceux de `config.toml`,
`keybindings.toml`, `triggers.toml`, du thème utilisé et de vos profils. **Supprimer**
en retire un de son fichier immédiatement, en conservant les commentaires et la mise en
forme du reste.

La ligne de commande les retire tous à la fois de `config.toml` et `keybindings.toml` :

```bash
graphene --prune-config
```

La commande liste les paramètres inconnus des deux fichiers et demande confirmation. Hors d'un terminal
interactif, elle ne change rien sauf si vous ajoutez `--yes` :

```bash
graphene --prune-config --yes
```

Les paramètres connus sont toujours conservés, même avec une valeur invalide, et un
fichier contenant une erreur de syntaxe TOML n'est jamais modifié. Un
`keybindings.toml` absent est créé à partir de son modèle.

## Liste des paramètres

Voici la liste complète. Les valeurs indiquées sont les valeurs par défaut.

### Général

| Paramètre  | Défaut   | Valeurs                                                                |
|------------|----------|------------------------------------------------------------------------|
| `language` | `"auto"` | `"auto"`, `"en-US"`, `"en-GB"`, `"fr"`, `"fr-CA"`, `"es"`, `"de"`, `"it"` : langue de l'interface (menus, palette, paramètres, bandeaux). `"en"` reste accepté pour `"en-US"`, et la casse est ignorée. `"auto"` suit la langue et la région du système : `fr_CA` donne le français (Canada), `fr_BE` le français, `en_GB` l'anglais (Royaume-Uni), `es_*`, `de_*` et `it_*` l'espagnol, l'allemand et l'italien quelle que soit la région (`es_MX` donne l'espagnol), toute autre langue l'anglais (États-Unis). Pour corriger une traduction, voir [Traduire Graphene](../../i18n/CONTRIBUTING.md) (en anglais). Une variante régionale affiche le texte de sa langue de base là où elle n'a pas le sien. Les nombres et les durées suivent aussi la langue (`1,280` en anglais, `1 280` en français), tout comme les erreurs de configuration. |

`language` se place en haut du fichier, avant toute section.

### `[font]`

| Paramètre | Défaut | Valeurs                                                                                    |
|-----------|--------|--------------------------------------------------------------------------------------------|
| `family`  | `""`   | Nom de la famille de police. Vide : police monospace du système. Sous Linux, `fc-list : family` liste les polices installées. |
| `size`    | `14.0` | Taille en points, de 6 à 72.                                                               |
| `line_height` | `1.3` | Hauteur d'une ligne, en multiple de la taille, de 1,0 à 2,0. |
| `letter_spacing` | `0.0` | Pixels logiques ajoutés entre les caractères, de -2 à 10 ; une valeur négative les rapproche. |
| `bold_family` | `""` | Famille de la police du texte en gras. Vide : `family`. |
| `bold_style` | `""` | Style du texte en gras : une graisse (`Thin`, `ExtraLight`, `Light`, `Regular`, `Medium`, `SemiBold`, `Bold`, `ExtraBold`, `Black`), suivie ou non de `Italic` ou `Oblique`. Vide : `Bold`. |
| `italic_family` | `""` | Famille de la police du texte en italique. Vide : `family`. |
| `italic_style` | `""` | Style du texte en italique : une graisse (`Thin`, `ExtraLight`, `Light`, `Regular`, `Medium`, `SemiBold`, `Bold`, `ExtraBold`, `Black`), suivie ou non de `Italic` ou `Oblique`. Vide : `Italic`. |
| `bold_italic_family` | `""` | Famille de la police du texte en gras italique. Vide : `family`. |
| `bold_italic_style` | `""` | Style du texte en gras italique : une graisse (`Thin`, `ExtraLight`, `Light`, `Regular`, `Medium`, `SemiBold`, `Bold`, `ExtraBold`, `Black`), suivie ou non de `Italic` ou `Oblique`. Vide : `Bold Italic`. |
| `fallback` | `[]` | Familles essayées, dans cet ordre, pour les caractères absents de `family`, par exemple `["Symbols Nerd Font", "Noto Color Emoji"]`. Un caractère qu'aucune n'a revient aux polices du système, comme sans liste. Une famille non installée est ignorée. Ces caractères n'entrent pas dans les ligatures. |
| `ligatures` | `true` | Affiche les ligatures des polices qui en ont (Fira Code, JetBrains Mono...) : `->`, `===` et autres sont dessinés comme un seul symbole. |
| `features` | `""`  | Features OpenType du texte du terminal, séparées par des espaces ou des virgules : `"ss01"` ou `"+ss01"` active une feature, `"-calt"` la désactive, `"cv05=2"` fixe une valeur. Un tag fait 4 caractères ; si un tag est répété, le dernier l'emporte. Exemple : `"zero ss01"`. |

Les caractères de cadre et les éléments de bloc (U+2500 à U+259F) ainsi que les
séparateurs Powerline (U+E0B0 à U+E0B3) ne viennent pas de la police : Graphene les trace
à la taille de la cellule, pour que les cadres et les séparateurs de l'invite restent
jointifs quels que soient la taille, l'interligne et l'espacement des caractères. Le gras,
l'italique et les paramètres de police ci-dessus ne changent pas leur forme. Le braille,
les sextants et les autres mosaïques viennent toujours de la police.

### `[window]`

| Paramètre            | Défaut      | Valeurs                                                                                    |
|----------------------|-------------|--------------------------------------------------------------------------------------------|
| `startup_mode`       | `"default"` | `"default"` : ouvrir à `width` × `height`. `"maximized"` : ouvrir la fenêtre maximisée. `"remember"` : ouvrir à la taille et dans l'état maximisé ou non de la dernière fenêtre fermée. |
| `width`              | `960`       | Largeur d'une nouvelle fenêtre, en pixels logiques (supérieure à zéro).                    |
| `height`             | `600`       | Hauteur d'une nouvelle fenêtre, en pixels logiques (supérieure à zéro).                    |
| `padding`            | `8`         | Espace minimal autour du texte, en pixels logiques (zéro ou plus).                         |
| `background_opacity` | `1.0`       | De `0.0` (transparent) à `1.0` (opaque). Voir [Thèmes](themes.md#fond-translucide).        |
| `progress`           | `true`      | Affiche la progression signalée par les programmes (OSC 9;4) dans les onglets, les barres de pane, les blocs et la barre des tâches. `false` la masque partout. |
| `startup`            | `"fresh"`   | `"fresh"` : une fenêtre avec un seul panneau. `"session"` : la dernière session (ci-après). `"layout"` : le layout `layouts.default`. `"picker"` : une liste demande quoi ouvrir. Voir [Ouverture au lancement](profiles-and-layouts.md#ouverture-au-lancement). Toutes les valeurs sauvegardent les fenêtres, pour qu'un passage à `"session"` retrouve la dernière. Avec `"session"`, Graphene sauvegarde la fenêtre ouverte au fil de l'eau (ses onglets, leurs noms, la disposition des panes, le répertoire de chaque shell et la taille de police de chaque pane) et la rouvre au lancement suivant, à sa taille et, sur le même écran, à sa place. Les fenêtres fermées ensemble, à moins de 15 secondes de la dernière (déconnexion, arrêt, plantage), reviennent toutes, chacune dans sa fenêtre ; une fenêtre fermée bien avant les autres ne revient pas. Un lancement pendant qu'une autre fenêtre est ouverte ouvre une fenêtre neuve. Chaque pane démarre un shell neuf, dans son répertoire sauvegardé ou, s'il n'existe plus, dans son plus proche parent encore présent. Lu au lancement seulement. Les fenêtres lancées avec `-e`, `--columns`, `--lines` ou `--no-restore` en sont exclues. Le [quick terminal](quick-terminal.md#restauration-de-session) est restauré à part. Les fenêtres dont les programmes ont survécu à un plantage ou ont été gardés en arrière-plan reviennent à la place, avec ces programmes (voir [Fermeture](tabs-and-panes.md#fermeture-et-confirmation)). |
| `on_close`           | `"ask"`     | Ce que fait la fermeture d'une fenêtre aux programmes qui y tournent encore : `"ask"` affiche un dialogue, `"keep"` les garde en arrière-plan pour que le lancement suivant les reprenne, `"stop"` les arrête. Cocher **Ne plus demander** dans le dialogue écrit la réponse ici. Quand seuls des shells tournent, la fenêtre se ferme et ils s'arrêtent, quelle que soit la valeur. Une fenêtre qui fait tourner ses programmes elle-même (voir le bandeau dans [Fermeture](tabs-and-panes.md#fermeture-et-confirmation)) et le quick terminal ne peuvent pas les garder : `"keep"` y demande. |
| `remote_control`     | `true`      | Si `graphene ctl` peut lister les fenêtres, onglets et panneaux depuis la ligne de commande ou un script (voir [Pilotage](remote-control.md)). `false` le refuse, dès la commande suivante. |

### `[scrollback]`

| Paramètre | Défaut  | Valeurs                                                 |
|-----------|---------|---------------------------------------------------------|
| `lines`   | `10000` | Nombre de lignes d'historique conservées, jusqu'à 100000. Les blocs marqués ont un second plafond de la même taille (voir [Signets](command-blocks.md#signets)). |
| `standard_marks` | `true` | `true` ou `false`. Découpe des [blocs de commandes](command-blocks.md#shells-sans-lintégration) aux marques OSC 133 d'un shell sans l'intégration, comme nushell ou un shell atteint avec `kubectl`. Lit aussi le [répertoire courant](command-blocks.md#répertoire-courant) qu'ils envoient avec OSC 7. |
| `subshell_integration` | `true` | `true` ou `false`. Un `bash`, `zsh` ou `fish` [tapé dans un shell intégré](command-blocks.md#shells-tapés-dans-un-shell-intégré), ou un shell ouvert avec [`sudo`](command-blocks.md#shells-ouverts-avec-sudo), [`su`](command-blocks.md#shells-ouverts-avec-su) ou [`docker` et `podman`](command-blocks.md#shells-ouverts-dans-un-conteneur), est intégré lui aussi, avec des blocs de commandes complets. |

### `[blocks]`

| Paramètre        | Défaut | Valeurs                                                          |
|------------------|--------|------------------------------------------------------------------|
| `show_duration`  | `true` | `true` ou `false`. Affiche la durée d'une commande, terminée ou en cours, dès 1 s, dans la [ligne d'en-tête](command-blocks.md#ligne-den-tête) de son bloc. |
| `show_exit_code` | `true` | `true` ou `false`. Y affiche le code de retour d'une commande en échec. |
| `show_start_time` | `true` | `true` ou `false`. Y affiche l'heure de lancement d'une commande, avec la date si ce n'est pas aujourd'hui. |
| `rerun_button` | `true` | `true` ou `false`. Affiche un bouton qui [relance la commande](command-blocks.md#relancer-une-commande) dans la ligne d'en-tête du bloc survolé. |
| `copy_command_button` | `true` | `true` ou `false`. Affiche un bouton qui copie la commande dans la ligne d'en-tête du bloc survolé. |
| `copy_output_button` | `true` | `true` ou `false`. Y affiche un bouton qui copie la sortie ; absent pendant l'exécution. |
| `menu_button` | `true` | `true` ou `false`. Y affiche un bouton qui ouvre le menu du bloc. Les sept désactivés, les blocs n'ont pas de ligne d'en-tête. |
| `failure_dashes` | `true` | `true` ou `false`. Met en tirets la barre d'état d'une [commande en échec](command-blocks.md#blocs). |

### `[history]`

L'[historique des blocs terminés](command-blocks.md#historique-des-blocs), désactivé par défaut.

| Clé | Défaut | Signification |
| --- | --- | --- |
| `enabled` | `false` | Enregistre les commandes terminées et leur sortie dans une base chiffrée, dont la clé est dans le trousseau du système. |
| `max_size_mb` | `500` | Taille en Mio au-delà de laquelle les blocs les plus anciens sont supprimés, au moins 1. |
| `max_age_days` | `90` | Âge en jours au-delà duquel un bloc est supprimé, au moins 1. |
| `hosts` | `[]` | Hôtes distants dont les blocs sont aussi enregistrés, chacun sous la forme `user@host`. |
| `exclude_commands` | `[]` | Lignes de commande non enregistrées, `*` remplaçant n'importe quel texte. |
| `exclude_directories` | `[]` | Dossiers dont les commandes, sous-dossiers compris, ne sont pas enregistrées : chemins complets, ou commençant par `~`. |

### `[cursor]`

| Paramètre  | Défaut    | Valeurs                                                                                 |
|------------|-----------|-----------------------------------------------------------------------------------------|
| `shape`    | `"block"` | `"block"` (bloc), `"beam"` (barre verticale) ou `"underline"` (souligné).               |
| `blinking` | `false`   | `true` ou `false`. Les programmes peuvent toujours changer eux-mêmes la forme et le clignotement du curseur. |

### `[effects]`

| Paramètre        | Défaut       | Valeurs |
|------------------|--------------|---------|
| `cursor`         | `"off"`      | `"off"`, `"glide"`, `"fade"` ou le chemin d'un shader `.wgsl` : effet du curseur. |
| `window`         | `"off"`      | `"off"`, `"crt"` ou le chemin d'un shader `.wgsl` : effet de la fenêtre. |
| `window_scope`   | `"terminal"` | `"terminal"` (le texte du terminal), `"interface"` (aussi les panneaux et les barres, pas les dialogues) ou `"window"` (tout) : zone de l'effet de fenêtre. |
| `animated`       | `false`      | `true` ou `false`. Redessine en continu pour vos propres shaders. Ignoré par les effets intégrés. |
| `reduced_motion` | `false`      | `true` ou `false`. Coupe toutes les animations. |

Le chemin d'un shader est relatif au dossier de configuration, et `~` désigne votre dossier
personnel. Un nom qui n'est ni une valeur listée ni un chemin finissant par `.wgsl` est signalé :
l'effet garde sa valeur précédente.

Voir [Effets visuels](effects.md).

### `[keyboard]`

| Paramètre | Défaut | Valeurs                                                                                                                           |
|-----------|--------|-----------------------------------------------------------------------------------------------------------------------------------|
| `ime`     | `true` | `true` ou `false`. Saisit le texte par la méthode de saisie (IME) du système dans la fenêtre terminal : texte CJK, emoji, caractères composés. |
| `sequence_timeout_ms` | `5000` | `0` à `60000`. Temps pour taper la touche suivante d'une séquence de raccourcis, en millisecondes ; `0` attend sans limite. |
| `key_hints_delay_ms` | `500` | `0` à `10000`. Attente avant d'afficher les suites d'une séquence ou d'un mode, en millisecondes ; `0` les affiche aussitôt. |

Sur macOS, `ime = false` empêche aussi les touches mortes de se combiner (`^` puis `e`
ne donne plus `ê`).

### `[selection]`

| Paramètre         | Défaut          | Valeurs                                                     |
|-------------------|-----------------|-------------------------------------------------------------|
| `word_separators` | (voir ci-dessous) | Caractères qui terminent un mot lors d'un double clic.    |

La valeur par défaut est :

```toml
word_separators = ",│`|\"' ()[]{}<>\t"
```

`:` n'est pas dans la liste : une URL ou un `hôte:port` est donc sélectionné en entier
par un double clic.

### `[clipboard]`

| Paramètre | Défaut | Valeurs |
|---|---|---|
| `program_write` | `"allow"` | `"allow"`, `"ask"` ou `"deny"` : autoriser, demander ou refuser qu'un programme copie du texte. Voir [Les programmes qui copient du texte](selection-and-clipboard.md#les-programmes-qui-copient-du-texte). |
| `confirm_paste` | `true` | `true` ou `false` : demander avant de coller plusieurs lignes dans un programme qui les exécuterait une à une. Voir [Coller plusieurs lignes](selection-and-clipboard.md#coller-plusieurs-lignes). |

### `[tabs]`

| Paramètre  | Défaut  | Valeurs                                                                    |
|------------|---------|----------------------------------------------------------------------------|
| `position` | `"top"` | Bord de la barre d'onglets : `"top"` (haut), `"bottom"` (bas), `"left"` (gauche) ou `"right"` (droite). Voir [Onglets et panneaux](tabs-and-panes.md#onglets). |
| `icons`    | `true`  | Affiche sur chaque onglet l'icône du programme de son panneau actif. Voir [Icônes des onglets](tabs-and-panes.md#icônes-des-onglets). |

### `[presentation]`

| Réglage              | Défaut | Valeurs                                                                                                                                                    |
|----------------------|--------|------------------------------------------------------------------------------------------------------------------------------------------------------------|
| `text_size`          | `150`  | Pourcentage de 100 à 300 : taille du texte des panneaux en [mode présentation](tabs-and-panes.md#mode-présentation). `100` garde la taille.                |
| `show_keys`          | `true` | `true` ou `false`. Affiche les raccourcis et touches spéciales pressés, jamais le texte tapé, en [mode présentation](tabs-and-panes.md#mode-présentation). |
| `mute_notifications` | `true` | `true` ou `false`. Ni notification de bureau ni badge en [mode présentation](tabs-and-panes.md#mode-présentation).                                         |
| `mask_secrets`       | `true` | `true` ou `false`. Remplace par des puces les secrets reconnus en [mode présentation](tabs-and-panes.md#mode-présentation) ; la détection ne les trouve pas tous. |

### `[theme]`

| Paramètre | Défaut             | Valeurs                                                                       |
|-----------|--------------------|-------------------------------------------------------------------------------|
| `name`    | `"graphene-night"` | Nom du thème : un thème intégré ou l'un de vos fichiers de thème.             |
| `light`   | non défini         | Thème utilisé quand le système est en mode clair. Nécessite aussi `dark`.     |
| `dark`    | non défini         | Thème utilisé quand le système est en mode sombre. Nécessite aussi `light`.   |
| `minimum_contrast` | `"off"` | Contraste auquel un texte trop peu lisible est corrigé à l'affichage : `"off"`, `"readable"` (4,5:1) ou `"strong"` (7:1). Voir [Thèmes](themes.md#contraste-minimal). |

Si `light` et `dark` sont tous deux définis, Graphene suit l'apparence du système et
`name` n'est pas utilisé. Quand le système demande plus de contraste, les thèmes à fort
contraste intégrés les remplacent. Voir
[Thèmes](themes.md#suivre-le-mode-clairsombre-du-système).

### `[layouts]`

| Paramètre | Défaut | Valeurs |
|---|---|---|
| `default` | non défini | Layout ouvert quand `window.startup` vaut `"layout"` : le nom d'un fichier du dossier `layouts` sans `.toml`. Voir [Ouverture au lancement](profiles-and-layouts.md#ouverture-au-lancement). |

### `[profiles]`

| Paramètre | Défaut | Valeurs |
|---|---|---|
| `default` | non défini | Profil des panneaux ouverts sans profil : le nom d'un fichier du dossier `profiles` sans `.toml`. Voir [Profils et layouts](profiles-and-layouts.md#profil-par-défaut). |
| `rules` | aucune | Tables `[[profiles.rules]]` changeant l'apparence d'un panneau selon ce qui y tourne. Voir [Changement automatique](profiles-and-layouts.md#changement-automatique). |

### Raccourcis clavier

Les raccourcis ne se règlent pas dans `config.toml` : ils ont leur propre fichier,
`keybindings.toml` (une section `[keybindings]`, même format). La syntaxe, les noms
d'actions et les raccourcis par défaut sont sur la page
[Raccourcis clavier](keybindings.md#modifier-les-raccourcis). Une section
`[keybindings]` trouvée dans `config.toml` est déplacée vers `keybindings.toml` au
démarrage.

### `[updates]`

| Paramètre  | Défaut   | Valeurs                                                                                         |
|------------|----------|-------------------------------------------------------------------------------------------------|
| `check`    | `true`   | `true` ou `false`. Rechercher une version plus récente sur GitHub ; `false` ne fait plus aucun appel réseau. |
| `interval` | `"auto"` | `"auto"`, `"6h"`, `"12h"`, `"24h"`, `"2d"`, `"3d"` ou `"1w"`. `"auto"` vaut 24 heures pour une version publiée, 6 heures pour une version de développement. |
| `whats_new` | `true`   | `true` ou `false`. Ouvrir le [journal des versions](getting-started.md#le-journal-des-versions) sur les changements au premier lancement d'une version plus récente. Ne fait aucun appel réseau : fonctionne aussi avec `check = false`. |

Le bouton **Journal des versions** sous ces paramètres ouvre le journal des versions, tout l'historique.

### `[notifications]`

| Paramètre           | Défaut  | Valeurs                                                                                    |
|---------------------|---------|--------------------------------------------------------------------------------------------|
| `program`           | `true`  | `true` ou `false`. Afficher les notifications demandées par les programmes (OSC 9, OSC 777). |
| `command_finished`  | `true`  | `true` ou `false`. Signaler la fin d'une commande qui a duré au moins `command_threshold` secondes. |
| `command_threshold` | `10`    | Nombre entier de secondes, au moins 1. Une valeur inférieure à 1 est refusée et la précédente conservée. |
| `bell`              | `false` | `true` ou `false`. Transformer la sonnerie du terminal en notification.                    |

Un changement s'applique à la notification suivante.

Les notifications des [triggers](triggers.md#notifications) sont demandées dans
`triggers.toml` : ces réglages ne les désactivent pas.

#### `[notifications.rate_limit]`

Empêche un programme qui boucle d'inonder le bureau : quelques notifications d'affilée
s'affichent toutes, puis elles sont espacées.

| Paramètre     | Défaut  | Valeurs                                                                                    |
|---------------|---------|--------------------------------------------------------------------------------------------|
| `burst_count` | `5`     | Nombre entier, au moins 1. Notifications qu'un panneau peut envoyer d'affilée avant d'être limité. |
| `per_second`  | `1.0`   | Nombre, zéro ou plus. Notifications par seconde une fois la rafale épuisée : `0.2` en donne une toutes les 5 secondes. `0` désactive la limite. |

Les deux sont aussi dans la section **Notifications** de
la [fenêtre des paramètres](#fenêtre-des-paramètres). Une valeur invalide est refusée et la
précédente conservée. Par exemple, pour permettre 3 notifications d'affilée,
puis une toutes les 5 secondes :

```toml
[notifications.rate_limit]
burst_count = 3
per_second = 0.2
```

- Chaque panneau a sa propre limite, partagée par ses programmes, ses commandes et sa
  sonnerie.
- Au-delà de la limite, seule la notification la plus récente du panneau est gardée. Elle
  s'affiche dès que la limite le permet, sauf si vous regardez le panneau ou le fermez
  avant.
- Les compteurs des onglets et des barres de panneau comptent aussitôt toutes les
  notifications, affichées ou non.
- Le nombre de notifications non vues sur l'icône de la fenêtre et les demandes
  d'attention de la fenêtre (la sonnerie) suivent les mêmes réglages, chacun de son côté.
  Le nombre rattrape le total exact, et baisse aussitôt ; les demandes en trop sont
  ignorées.

#### Prise en charge par le bureau

Sous Linux, les notifications passent par le serveur de notifications du bureau, via
D-Bus : chaque panneau en affiche au plus une, un clic dessus ramène le panneau, et le
nombre de notifications non vues de la fenêtre s'affiche sur l'icône de la barre des
tâches avec les docks qui le permettent (KDE Plasma, le dock d'Ubuntu, Dash to Dock).
Sans serveur de notifications, seuls les compteurs des onglets et des barres de panneau
s'affichent. Sous Wayland, ramener la fenêtre au premier plan après un clic dépend du
compositeur.

Sous macOS, les notifications passent par le centre de notifications, qui demande
l'autorisation à la première : chaque panneau en affiche au plus une, un clic dessus
ramène le panneau, et le nombre de notifications non vues de la fenêtre s'affiche sur
l'icône du Dock. Les notifications demandent de lancer Graphene depuis `Graphene.app` ;
lancé autrement, seuls le badge du Dock et les compteurs des onglets et des barres de
panneau s'affichent.

### `[quick_terminal]`

Un terminal qui glisse depuis un bord de l'écran et reste résident entre deux
utilisations. Disponible sous macOS et sous Linux, avec X11 et, par XWayland, sous
Wayland ; sans XWayland, il ne démarre pas et sa section des paramètres est désactivée. Voir [Quick terminal](quick-terminal.md)
pour la commande qui l'affiche.

| Paramètre            | Défaut     | Valeurs                                                                                    |
|----------------------|------------|--------------------------------------------------------------------------------------------|
| `enabled`            | `false`    | `true` ou `false`. Autoriser Graphene à démarrer le quick terminal. Tant qu'il vaut `false`, il n'est jamais lancé et `graphene --quick-toggle` échoue. S'applique au prochain démarrage de Graphene. |
| `hotkey`             | `""`       | Raccourci global natif qui affiche ou masque le quick terminal, écrit comme un [raccourci clavier](#raccourcis-clavier) (`"Ctrl+F12"`). Vide : aucun. Sous Wayland, le bureau demande de le confirmer et peut utiliser une autre touche : voir [Raccourci global](quick-terminal.md#raccourci-global). |
| `edge`               | `"top"`    | Bord de l'écran d'où il glisse : `"top"`, `"bottom"`, `"left"` ou `"right"`.               |
| `size`               | `40`       | Pourcentage de l'écran, de 10 à 100 : la hauteur pour `top` et `bottom`, la largeur pour `left` et `right`. L'autre dimension prend tout l'écran. |
| `screen`             | `"active"` | `"active"` (l'écran sous le curseur de la souris), `"primary"`, ou le nom d'un écran. Un nom qui ne correspond à aucun écran revient à `"active"`. |
| `animation_ms`       | `150`      | Durée du glissement en millisecondes, `0` pour aucun, au plus 1000.                        |
| `hide_on_focus_loss` | `true`     | `true` ou `false`. Masquer le quick terminal quand il perd le focus.                       |
| `autostart`          | `false`    | `true` ou `false`. Démarrer le quick terminal masqué à l'ouverture de session. Voir [Démarrer avec la session](quick-terminal.md#démarrer-avec-la-session). |

`edge`, `size`, `screen` et `animation_ms` s'appliquent au prochain affichage du quick
terminal.

### `[help]`

| Paramètre | Défaut | Valeurs                                                                                        |
|-----------|--------|------------------------------------------------------------------------------------------------|
| `tips`    | `true` | `true` ou `false`. Afficher chaque [astuce](getting-started.md#astuces) une fois, quand sa fonction devient utile, et les [explications des commandes en échec](command-blocks.md#commandes-en-échec). `false` coupe les deux. La [fenêtre des premiers pas](getting-started.md#la-fenêtre-des-premiers-pas) s'ouvre une fois dans les deux cas. |

### `[snippets]`

| Paramètre | Défaut | Valeurs |
|-----------|--------|---------|
| `project` | `true` | `true` ou `false`. Charger le dossier `.graphene/snippets/` du dossier courant et de chacun de ses dossiers parents. |
| `folders` | `[]`   | Liste de chemins. Dossiers de snippets supplémentaires, ou de projets, dont les snippets sont disponibles quand le dossier courant est à l'intérieur. `~` désigne votre dossier personnel. Écrit par les réglages. |

Les snippets globaux sont les fichiers `*.toml` du dossier `snippets` du dossier de configuration.

### `[ssh]`

| Paramètre     | Défaut    | Valeurs |
|---------------|-----------|---------|
| `integration` | `"cache"` | `"cache"`, `"ephemeral"`, `"ask"` ou `"off"` : intégration shell des hôtes joints par `ssh`. `"cache"` copie les scripts une fois sur l'hôte, `"ephemeral"` les envoie à chaque connexion sans laisser de fichier, `"ask"` demande à la première connexion, `"off"` est un `ssh` brut. |

`[ssh.hosts]` contient les exceptions : une clé `"utilisateur@hôte"` ou `"hôte"` par hôte, avec l'une de ces mêmes valeurs. `utilisateur@hôte` est cherché en premier, puis `hôte`, puis `integration`. Une valeur inconnue est signalée : `integration` garde alors sa valeur précédente, une entrée d'hôte est ignorée. Voir [Sessions SSH](command-blocks.md#sessions-ssh).

```toml
[ssh]
integration = "cache"

[ssh.hosts]
"deploy@prod.example.com" = "ephemeral"
"backup.example.com" = "off" # tous les utilisateurs de cet hôte
```

### `[links]`

| Paramètre    | Défaut | Valeurs |
|--------------|--------|---------|
| `file_paths` | `true` | `true` ou `false` : les [chemins de fichiers](images-and-links.md#chemins-de-fichiers) affichés dans les sorties sont cliquables. Les liens `file:` ne sont pas concernés. |
| `open`       | `[]`   | Règles choisissant comment les fichiers s'ouvrent selon leur extension. La première règle qui correspond l'emporte. |

Une règle a `extensions` (une liste, sans le point, casse ignorée), `command` et un `mode`
facultatif : `"auto"` (défaut : un panneau pour les éditeurs de terminal, sinon à part),
`"pane"` ou `"external"`. Dans `command`, `{file}`, `{line}` et `{column}` sont remplacés
(ligne et colonne valent 1 si elles sont inconnues). La commande n'est pas exécutée par un
shell. Sans `{file}`, le fichier est ajouté à la fin, avec la ligne pour les éditeurs que
Graphene connaît. Une règle invalide est signalée et ignorée.

Les deux clés se modifient aussi dans la section **Liens** des réglages : l'interrupteur, puis un tableau avec une ligne par règle. Une ligne est enregistrée dès qu'elle a une extension et une commande. Modifier le tableau réécrit la liste : les commentaires qu'elle contient et les règles ignorées car invalides sont supprimés.

```toml
[links]
open = [
  { extensions = ["png", "jpg"], command = "gimp {file}", mode = "external" },
  { extensions = ["md"], command = "nvim +{line} {file}" },
]
```

### `[hints]`

| Paramètre  | Défaut | Valeurs |
|------------|--------|---------|
| `patterns` | `[]` | Vos propres cibles, sous forme de tables avec un `name` et une `regex`. |

`regex` suit la syntaxe de la recherche par expression régulière. Un motif au nom vide, à l’expression non valide ou qui accepte un texte vide est signalé et ignoré ; les autres sont gardés. Les changements s’appliquent à l’affichage suivant des étiquettes.

```toml
[hints]
patterns = [
  { name = "ticket", regex = "[A-Z]+-[0-9]+" },
]
```

Les motifs se modifient aussi dans la section **Hints** des réglages, dans un tableau avec une ligne par motif. Une ligne est écrite dès qu’elle a un nom et une expression valide. Modifier le tableau réécrit la liste : les commentaires qu’elle contient et les motifs ignorés car non valides sont retirés.

### `[secrets]`

`rules` modifie et complète les règles qui reconnaissent les secrets, utilisées par la [fenêtre d'export](command-blocks.md#masquer-les-secrets), l'[historique des blocs](command-blocks.md#historique-des-blocs) et l'[assistant](assistant.md#ce-qui-est-envoyé). Les règles fournies sont livrées avec Graphene, une mise à jour apporte donc les nouvelles : votre fichier ne contient que vos changements.

| Clé | Valeurs |
|---|---|
| `name` | Obligatoire. Le nom d'une règle fournie la modifie ; un autre nom ajoute une règle. |
| `regex` | L'expression, obligatoire pour vos règles. Le secret est le groupe nommé `v`, `d`, `s`, `od` ou `os`, sinon toute la correspondance. |
| `ignore` | Une expression : un secret qu'elle trouve reste en clair. `""` n'en ignore aucun. Les règles fournies ignorent les références et les emplacements comme `$NAME`, `<name>` ou `***`. |
| `enabled` | `false` désactive la règle. |

```toml
[secrets]
rules = [
  { name = "jwt", enabled = false },
  { name = "my-token", regex = "MYT-[0-9a-f]{32}" },
]
```

Les règles fournies sont `private-key`, `github-token`, `github-fine-grained-token`, `gitlab-token`, `aws-access-key`, `slack-token`, `stripe-key`, `openai-anthropic-key`, `google-api-key`, `npm-token`, `hugging-face-token`, `jwt`, `authorization-header`, `url-password`, `assignment`, `pass-assignment`, `secret-option` et `curl-user`. La section **Secrets** des réglages les liste toutes, à gauche, chacune avec une case pour la désactiver ; la règle choisie s'affiche à droite, avec son expression entière et les valeurs qu'elle ignore, et un bouton pour la rétablir si elle est modifiée. **Ajouter une règle** ajoute les vôtres. Une règle non valide est signalée et ignorée.

### `[ai]`

| Paramètre | Défaut | Valeurs |
|---|---|---|
| `enabled` | `false` | `true` ou `false` : l'assistant IA. |
| `provider` | `""` | Fournisseur par défaut : le nom d'une table `[ai.providers.<nom>]`. Vide pour le premier dans l'ordre alphabétique. `"@last-used"` pour celui de la dernière demande envoyée. Avec `"@last-used"`, le modèle choisi est retenu aussi. |

Chaque table `[ai.providers.<nom>]` décrit un fournisseur. Son nom ne contient que des lettres sans accent, des chiffres, `-` et `_`.

| Clé | Types | Valeurs |
|---|---|---|
| `type` | tous | `"claude-code"` ou `"codex"` pour la commande de ce nom et son propre compte, `"openai"` ou `"anthropic"` pour une API à ce format. Obligatoire. |
| `model` | tous | Nom du modèle. Obligatoire pour une API ; une commande a le sien par défaut. |
| `models` | tous | Modèles proposés dans le panneau en plus de `model` : une table `[[ai.providers.<nom>.models]]` chacun, avec `name` et `images` (`true` quand le modèle lit les images, `false` par défaut). Aucun nom en double. |
| `base_url` | API | Adresse de l'API, en `https`. `http` n'est accepté que vers cet ordinateur (`localhost`, `127.0.0.0/8`, `::1`). Sans elle, l'API publique d'OpenAI ou d'Anthropic. |
| `api_key_env` | API | Nom de la variable d'environnement qui contient la clé d'API. Sans elle, la clé vient du trousseau du système. |
| `auth` | API | En-tête qui porte la clé : `"bearer"` (`Authorization: Bearer`) ou `"x-api-key"`. Sans elle, `bearer` pour `openai` et `x-api-key` pour `anthropic`. |
| `headers` | API | Table d’en-têtes HTTP supplémentaires, envoyés en clair avec chaque demande. Un en-tête de même nom qu’un de ceux de Graphene le remplace. `{session_id}` dans une valeur est remplacé par un identifiant de la conversation. `content-type`, `content-length`, `host`, `connection` et `transfer-encoding` sont refusés, ainsi que `authorization`, `x-api-key`, `api-key` et `cookie`, dont la valeur est secrète et va dans `secret_headers`. |
| `secret_headers` | API | Noms des en-têtes HTTP dont la valeur est secrète, comme `["authorization"]`. Les valeurs sont dans le trousseau du système, saisies dans les réglages, jamais dans ce fichier. Une demande s’arrête quand l’une manque. Avec `authorization`, `x-api-key` ou `api-key`, la clé d’API est facultative. |
| `command` | commande | Chemin de la commande, quand elle n'est pas dans le `PATH` de Graphene. |
| `preview` | tous | `"auto"` (par défaut) montre le contenu avant l'envoi à un fournisseur distant, `"always"` aussi à un fournisseur local. |

Une clé d'API ne s'écrit jamais dans ce fichier : une clé `api_key` est signalée et ignorée. Un fournisseur avec une valeur invalide ou sans une clé obligatoire est ignoré en entier, ou reste tel qu'il était quand le fichier est rechargé.

Ces clés ont aussi leurs contrôles dans la section **Assistant IA** des réglages, qui enregistre une clé d’API dans le trousseau du système et teste un fournisseur.

Pour une API, les réglages peuvent aussi charger la liste des modèles du serveur (`GET <base_url>/models`, ou `<base_url>/v1/models` pour `anthropic`), avec la clé et les en-têtes d’une demande.

```toml
[ai]
enabled = true
provider = "claude"

[ai.providers.claude]
type = "claude-code"

[ai.providers.ollama]
type = "openai"
base_url = "http://localhost:11434/v1"
model = "<model>"

[ai.providers.work]
type = "anthropic"
model = "<model>"
api_key_env = "ANTHROPIC_API_KEY"

[[ai.providers.work.models]]
name = "<model>"
images = true

[ai.providers.work.headers]
x-session = "{session_id}"
```

## Recherche de mises à jour

Tant que `updates.check` vaut `true`, Graphene demande en arrière-plan à GitHub si une
version plus récente existe, au plus une fois par `updates.interval`. C'est la seule
requête réseau que fait Graphene. Quand une version plus récente existe, un bandeau en
haut de la fenêtre propose :

- **Voir la version** : ouvre la page de la version dans votre navigateur ;
- **Ignorer cette version** : masque le bandeau définitivement, jusqu'à une version
  encore plus récente ;
- **×** : le masque jusqu'au prochain lancement.

Un dernier contrôle daté dans le futur, vestige d'une horloge système fausse, ne repousse
plus le suivant : Graphene le traite comme si aucun contrôle n'avait eu lieu et revérifie
au prochain lancement.

## Redémarrer après une mise à jour

Quand une version plus récente de Graphene est installée pendant qu'une fenêtre ou le
[quick terminal](quick-terminal.md) tourne, un bandeau en haut l'indique dans la minute, ou
dès que vous y revenez : *Graphene 0.6.0 est installé*. Il propose :

- **Redémarrer** : rouvre cette fenêtre sur la nouvelle version, avec sa taille, ses
  onglets et ses panneaux ; les autres fenêtres et le quick terminal suivent ;
- **×** : masque le bandeau jusqu'à l'installation d'une version encore plus récente.

Plusieurs bandeaux peuvent s'afficher en même temps, empilés depuis le haut de la fenêtre : les erreurs de configuration, puis les programmes qui s'arrêtent avec la fenêtre, puis celui-ci, puis la vérification des mises à jour ci-dessus, qui écarte une version déjà installée. En fermer un laisse les autres.

Les programmes continuent de tourner pendant le redémarrage, puisqu'ils tournent dans le
[processus d'arrière-plan](tabs-and-panes.md#fermeture-et-confirmation). Dans une fenêtre qui
indique *Les programmes de cette fenêtre s'arrêteront à sa fermeture* (le bandeau s'affiche
une fois celui-ci fermé), ils s'arrêtent, et la fenêtre ne redémarre que depuis son propre
bandeau : une confirmation est demandée si l'un d'eux tourne
encore, comme à la fermeture de la fenêtre ([`window.on_close`](#window) à `"stop"` la
supprime), puis les onglets se rouvrent avec des shells neufs dans leurs répertoires, quoi que
dise `window.startup`.

Vous pouvez aussi redémarrer à la demande, sans attendre une version plus récente : lancez `graphene --restart` depuis n'importe quel terminal, ou l'action **Redémarrer Graphene** de la palette de commandes (pas de raccourci par défaut ; donnez-en un à l'action `restart` dans les raccourcis). Le processus d'arrière-plan passe au binaire courant, et chaque fenêtre qui lui est attachée se rouvre avec ses onglets, ses panneaux et ses programmes toujours en cours ; les fenêtres gardées en arrière-plan restent telles quelles. `graphene --restart` n'ouvre aucune fenêtre et n'accepte aucune autre option, hormis `--help` : avec une autre, il affiche une erreur et quitte avec le code 2. Sans processus d'arrière-plan, il ouvre une fenêtre, comme `graphene` seul ; si la passation échoue, il en affiche la raison et quitte avec le code 1. Depuis la palette, une fenêtre dont la passation échoue se rouvre seule sur le processus existant et les autres restent ouvertes. Une fenêtre dont les programmes tournent dans son propre processus se redémarre elle-même, avec la confirmation décrite plus haut, et `graphene --restart` n'y touche pas.

Cela ne fait aucune requête réseau et ne dépend pas de `updates.check`. Graphene regarde
l'exécutable depuis lequel il a été lancé : une AppImage téléchargée sous un autre nom n'est
pas remarquée, et une version plus ancienne remise en place non plus.

## État enregistré

Graphene conserve quelques fichiers d'un lancement à l'autre : la taille de la dernière
fenêtre (pour `startup_mode = "remember"`), le résultat de la dernière recherche de mise
à jour, les actions récemment lancées depuis la palette de commandes, la largeur du
[panneau d'aide](getting-started.md#le-panneau-daide) et si la fenêtre des premiers pas a été affichée. Le
sous-dossier `sessions/` contient un fichier par
fenêtre ouverte, réécrit pendant qu'elle tourne et gardé après sa fermeture pour le
lancement suivant.

| Système | Dossier d'état                              |
|---------|---------------------------------------------|
| Linux   | `~/.local/state/graphene/`                  |
| macOS   | `~/Library/Application Support/graphene/`   |

Si `XDG_STATE_HOME` est défini, `$XDG_STATE_HOME/graphene/` est utilisé à la place.
Supprimer ce dossier est sans danger.

## Journaux

Graphene écrit les avertissements et les erreurs sur sa sortie d'erreur standard. La
variable d'environnement `RUST_LOG` règle le niveau (par défaut `warn`), par exemple :

```bash
RUST_LOG=info graphene
```

Lancez Graphene depuis un autre terminal pour les voir.
