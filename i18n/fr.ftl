# French. Same identifiers as en-US.ftl, which documents each message.

## Terminal actions

copy = Copier
paste = Coller
scroll-page-up = Remonter d'une page
scroll-page-down = Descendre d'une page
scroll-line-up = Remonter d'une ligne
scroll-line-down = Descendre d'une ligne
move-tab-left = Déplacer l'onglet à gauche
move-tab-right = Déplacer l'onglet à droite
move-tab-to-new-window = Déplacer l'onglet vers une nouvelle fenêtre
move-tab-to-window = Déplacer l'onglet vers une fenêtre…
move-tab = Déplacer vers la fenêtre
add-to-tab-group = Ajouter à un groupe
move-to-tab-group = Déplacer vers le groupe
move-to-new-window = Nouvelle fenêtre
move-to-other-window = { $title } ({ $tabs ->
    [one] 1 onglet
   *[other] { $tabs } onglets
})
move-tab-placeholder = Choisissez une fenêtre
untitled-window = Fenêtre sans titre
scroll-to-top = Aller tout en haut
scroll-to-bottom = Aller tout en bas
font-size-increase = Agrandir la police
font-size-decrease = Réduire la police
font-size-reset = Taille de police par défaut
font-size-reset-all = Taille de police par défaut dans tous les panes

## Command blocks actions

previous-block = Bloc de commande précédent
next-block = Bloc de commande suivant
select-all-blocks = Sélectionner tous les blocs
clear-block-selection = Tout désélectionner
select-block = Sélectionner le bloc
deselect-block = Désélectionner le bloc
select-up-to-here = Sélectionner jusqu'ici
copy-command = Copier la commande du bloc
copy-output = Copier la sortie du bloc
copy-block = Copier le bloc
toggle-fold = Replier / déplier le bloc
toggle-fold-all = Replier / déplier tous les blocs
fold-block = Replier le bloc
unfold-block = Déplier le bloc
rerun-block = Relancer le bloc
ssh-reconnect = Reconnecter en SSH
watch-block = Relancer le bloc à chaque changement
stop-watch = Arrêter la surveillance
block-submenu = Bloc
data-submenu = Données
toggle-bookmark = Marquer le bloc / retirer le signet
toggle-structured-view = Vue structurée / texte
show-as-format = Afficher en { $format }
show-as-text = Afficher le texte
toggle-filter = Filtrer la sortie / texte
filter-output = Filtrer la sortie
copy-result = Copier le résultat
copy-as-command = Copier en commande
copy-value = Copier la valeur
copy-row = Copier la ligne
copy-subtree = Copier le sous-arbre
copy-path = Copier le chemin
copy-all = Copier tout
copy-all-shown = Copier tout : l’affichage
copy-all-data = Copier tout : tout
export-data = Exporter les données
export-data-shown = Exporter : l’affichage
export-data-all = Exporter : tout
structured-text = Texte
structured-table = Tableau
structured-filter = Filtre :
structured-slow = Sortie volumineuse : la vue structurée peut être lente
filter-label = Filtrer
filter-keep = garder
filter-exclude = exclure
filter-before = avant
filter-after = après
filter-add-text = + texte
filter-waiting = en attente de la fin du JSON
filter-not-json = l'entrée n'est pas du JSON
filter-truncated = sortie coupée : trop grande
filter-lines = { $shown ->
    [one] { $shown } ligne
   *[other] { $shown } lignes
}
# $shown: the lines the filter leaves; $total: the lines of the output.
filter-count = { $total ->
    [one] { $shown } / { $total } ligne
   *[other] { $shown } / { $total } lignes
}
block-menu = Menu du bloc
rerun-no-command = Ce bloc n'a pas de commande à relancer.
rerun-other-host = L'invite n'est pas sur l'hôte où cette commande a été lancée.
reconnect-no-connection = Aucune connexion coupée à rétablir.
rerun-no-directory-change = Ce shell ne peut pas aller dans le répertoire du bloc.
rerun-directory-title = Lancer dans le répertoire du bloc ?
rerun-directory-message = L'invite n'est plus dans le répertoire où cette commande a été lancée.
rerun-directory-unavailable = Ce shell ne peut pas y retourner pour une seule commande. Ouvrez-en un nouveau.
rerun-directory-original = Bloc :   { $path }
rerun-directory-current = Invite : { $path }
rerun-here = Lancer ici
rerun-original = Répertoire d'origine
rerun-directory-failed = Commande non lancée : impossible d'aller dans { $path }
watch-remote = Les fichiers d'un hôte distant ne peuvent pas être surveillés.
watch-no-thread = Les fichiers ne peuvent pas être surveillés.
watch-indicator = Surveillé
watch-stop-tooltip = Arrêter la surveillance de { $path }
watch-box-title = Relancer à chaque changement de fichier
watch-box-directory = Répertoire surveillé
watch-box-patterns = Ignorer aussi
watch-box-patterns-hint = Motifs comme dans .gitignore, un par ligne. Les fichiers exclus par .gitignore sont déjà ignorés.
watch-box-keys = { $modifier }+Entrée : démarrer   Tab : champ suivant   Échap : annuler
watch-no-directory = Ce répertoire n'existe pas.
watch-invalid-pattern = Motif invalide : { $pattern }
watch-directory-gone = Surveillance arrêtée : le répertoire a été supprimé.
watch-limit = Surveillance arrêtée : la limite système de fichiers surveillés est atteinte. Ignorez plus de fichiers ou surveillez un répertoire plus petit.
watch-failed = Surveillance arrêtée : { $error }
watch-stopped-cleared = Surveillance arrêtée : l'écran a été effacé.
watch-stopped-host = Surveillance arrêtée : le shell a changé d'hôte.
blocks-selected = { $count ->
    [one] 1 bloc sélectionné
   *[other] { $count } blocs sélectionnés
}
selection-export = Exporter
block-status-bar = Clic : sélectionner le bloc · Maj+clic : une suite · { $modifier }+clic : ajouter ou retirer
name-bookmark = Nommer le signet
previous-bookmark = Signet précédent
next-bookmark = Signet suivant
list-bookmarks = Liste des signets
create-trigger = Créer un trigger
bookmark-block = Marquer le bloc
remove-bookmark = Retirer le signet
lines-hidden = { $rows ->
    [one] { $rows } ligne masquée
   *[other] { $rows } lignes masquées
}
# Explications sous la dernière commande en échec, puis le bouton qui insère la commande
# suggérée à l'invite.
failure-command-not-found = La commande « { $name } » est introuvable. Elle n'est peut-être pas installée, ou son nom est mal écrit.
failure-command-unknown = Une commande est introuvable. Elle n'est peut-être pas installée, ou son nom est mal écrit.
failure-not-executable = « { $path } » n'a pas le droit d'être exécuté. Donnez-lui le droit d'exécution, puis relancez.
failure-permission = Vous n'avez pas le droit d'accéder à « { $path } ». Vérifiez son propriétaire et ses droits.
failure-permission-unknown = Vous n'avez pas le droit de faire cela. Vérifiez les droits des fichiers concernés.
failure-no-such-file = « { $path } » n'existe pas. Vérifiez le nom et le dossier où vous êtes.
failure-no-such-file-unknown = Un fichier ou un dossier n'existe pas. Vérifiez les noms et le dossier où vous êtes.
failure-port-in-use = Le port { $port } est déjà utilisé par un autre programme. Arrêtez-le, ou choisissez un autre port.
failure-port-in-use-unknown = Le port réseau est déjà utilisé par un autre programme. Arrêtez-le, ou choisissez un autre port.
failure-disk-full = Le disque est plein. Libérez de la place, puis relancez la commande.
failure-insert = Insérer
failure-run = Exécuter

## Search bar

open-search = Rechercher dans l'historique du panneau
open-history = Rechercher dans l'historique des blocs
hints = Étiqueter les cibles à l'écran
copy-mode = Mode copie
copy-left = Curseur à gauche
copy-right = Curseur à droite
copy-up = Curseur vers le haut
copy-down = Curseur vers le bas
copy-word-next = Mot suivant
copy-word-previous = Mot précédent
copy-word-end = Fin du mot
copy-line-start = Début de la ligne
copy-line-end = Fin de la ligne
copy-first-non-blank = Premier caractère de la ligne
copy-page-up = Curseur une page plus haut
copy-page-down = Curseur une page plus bas
copy-block-start = Début du bloc
copy-block-end = Fin du bloc
copy-select = Sélectionner des caractères
copy-select-lines = Sélectionner des lignes
copy-select-block = Sélectionner un rectangle
copy-extend-left = Étendre la sélection à gauche
copy-extend-right = Étendre la sélection à droite
copy-extend-up = Étendre la sélection vers le haut
copy-extend-down = Étendre la sélection vers le bas
hint-open = Ouvrir
hint-insert = Insérer
# Name of the global shortcut, shown by the desktop under Wayland.
global-shortcut-description = Afficher ou masquer le terminal rapide
hint-help = Mode hints · Tapez une étiquette, puis c copier · o ouvrir · i insérer · Espace en cocher plusieurs · Échap quitter
hint-check = Cocher / décocher
hint-checked = Mode hints · { $count } cochée(s) · Tapez une autre étiquette puis Espace, ou Entrée pour agir · Échap quitter
search-placeholder = Rechercher
invalid-regex = Regex invalide
search-zone-both = Tout
search-zone-command = Commandes
search-zone-output = Sorties
search-status-all = Tous
search-status-success = Succès
search-status-failure = Échecs

## Tabs and panes actions

new-window = Nouvelle fenêtre
toggle-fullscreen = Basculer en plein écran
toggle-presentation-mode = Activer ou désactiver le mode présentation
reopen-closed = Rouvrir l'onglet ou le panneau fermé
new-tab = Nouvel onglet
close-tab = Fermer l'onglet
close-pane = Fermer le panneau
next-tab = Onglet suivant
previous-tab = Onglet précédent
go-to-tab = Aller à l'onglet { $tab }
split-right = Diviser à droite
split-down = Diviser en bas
focus-pane = { $direction ->
    [left] Aller au panneau de gauche
    [right] Aller au panneau de droite
    [up] Aller au panneau du haut
   *[down] Aller au panneau du bas
}
resize-pane = { $direction ->
    [left] Redimensionner le panneau vers la gauche
    [right] Redimensionner le panneau vers la droite
    [up] Redimensionner le panneau vers le haut
   *[down] Redimensionner le panneau vers le bas
}
next-pane = Panneau suivant
previous-pane = Panneau précédent
toggle-zoom = Agrandir / réduire le panneau
toggle-broadcast-all = Diffuser la saisie à tous les panneaux / arrêter
toggle-pane-private = Panneau privé : ne rien enregistrer / arrêter
toggle-tab-private = Onglet privé : ne rien enregistrer / arrêter
zoom-pane = Agrandir le panneau
unzoom-pane = Réduire le panneau
split-vertical = Diviser verticalement
split-horizontal = Diviser horizontalement
equalise-panes = Égaliser les panneaux
detach-pane = Déplacer le panneau dans un nouvel onglet
rename-tab = Renommer l'onglet
tab-color = { $color ->
    [red] Colorer l'onglet en rouge
    [green] Colorer l'onglet en vert
    [yellow] Colorer l'onglet en jaune
    [blue] Colorer l'onglet en bleu
    [magenta] Colorer l'onglet en magenta
    [cyan] Colorer l'onglet en cyan
    [custom] Colorer l'onglet d'une couleur libre...
   *[default] Retirer la couleur de l'onglet
}
tab-color-menu = Couleur
tab-color-name = { $color ->
    [red] Rouge
    [green] Vert
    [yellow] Jaune
    [blue] Bleu
    [magenta] Magenta
    [cyan] Cyan
    [custom] Autre...
   *[default] Par défaut
}
tab-color-heading = Couleur de l'onglet
tab-color-hint = Saisissez une couleur #rrggbb, ou laissez vide pour celle par défaut.
tab-color-invalid = Ce n'est pas une couleur : tapez # puis six chiffres hexadécimaux.
# Entrées du menu d'onglet, du menu d'une étiquette de groupe et de la palette.
new-tab-group = Nouveau groupe d'onglets
remove-tab-from-group = Retirer du groupe
rename-tab-group = Renommer le groupe
collapse-tab-group = Replier le groupe
expand-tab-group = Déplier le groupe
ungroup-tabs = Dissoudre le groupe
tab-group-menu = Groupe
tab-group-color = { $color ->
    [red] Colorer le groupe d'onglets en rouge
    [green] Colorer le groupe d'onglets en vert
    [yellow] Colorer le groupe d'onglets en jaune
    [blue] Colorer le groupe d'onglets en bleu
    [magenta] Colorer le groupe d'onglets en magenta
    [cyan] Colorer le groupe d'onglets en cyan
   *[custom] Colorer le groupe d'onglets avec une couleur personnalisée...
}
tab-group-color-heading = Couleur du groupe
tab-group-color-hint = Saisissez une couleur #rrggbb.
tab-icon = { $icon ->
    [shell] Icône de l'onglet : Shell
    [editor] Icône de l'onglet : Éditeur
    [ssh] Icône de l'onglet : SSH
    [docker] Icône de l'onglet : Conteneurs
    [kubernetes] Icône de l'onglet : Kubernetes
    [git] Icône de l'onglet : Git
    [python] Icône de l'onglet : Python
    [rust] Icône de l'onglet : Rust
    [javascript] Icône de l'onglet : JavaScript
    [java] Icône de l'onglet : Java
    [database] Icône de l'onglet : Base de données
    [build] Icône de l'onglet : Compilation
    [packages] Icône de l'onglet : Paquets
    [files] Icône de l'onglet : Gestionnaire de fichiers
    [pager] Icône de l'onglet : Lecture paginée
    [monitor] Icône de l'onglet : Moniteur système
    [network] Icône de l'onglet : Réseau
    [assistant] Icône de l'onglet : Assistant
    [program] Icône de l'onglet : Autre programme
   *[automatic] Icône d'onglet automatique
}
tab-icon-menu = Icône
tab-icon-name = { $icon ->
    [shell] Shell
    [editor] Éditeur
    [ssh] SSH
    [docker] Conteneurs
    [kubernetes] Kubernetes
    [git] Git
    [python] Python
    [rust] Rust
    [javascript] JavaScript
    [java] Java
    [database] Base de données
    [build] Compilation
    [packages] Paquets
    [files] Gestionnaire de fichiers
    [pager] Lecture paginée
    [monitor] Moniteur système
    [network] Réseau
    [assistant] Assistant
    [program] Autre programme
   *[automatic] Automatique
}
themes = Thèmes
more-themes = Plus...
command-palette = Palette de commandes
insert-snippet = Insérer un snippet
snippets-placeholder = Saisir un snippet
bookmarks-placeholder = Saisir un signet ou une commande
startup-placeholder = Choisir quoi ouvrir
restore-last-session = Restaurer la dernière session
empty-window = Fenêtre vide
layout-tag = Layout
snippet-popup-keys = Tab : valeur suivante · Maj+Tab : précédente · Entrée : insérer · Échap : annuler
snippet-global = global
add = Ajouter
remove = Retirer
snippets-global-root = Snippets globaux
snippets-project-root = Projet { $name }
# $path: the current folder of the active pane.
snippets-current-root = Dossier courant : { $path }
snippets-current-pending = .graphene/snippets sera créé au premier snippet
snippets-add-folder = Ajouter un emplacement
snippets-add-folder-hint = Un dossier de snippets, ou un projet qui a un dossier .graphene/snippets. ~ désigne le dossier personnel.
snippets-folder-missing = Ce dossier n'existe pas
snippets-new-category = Nouvelle catégorie
snippets-subcategory = Sous-catégorie
snippets-no-category = Sans catégorie
snippets-search = Rechercher un snippet
snippets-move = Déplacer
snippets-warnings = Avertissements
snippets-advanced = Options avancées
snippets-new-snippet = Nouveau snippet
snippets-name-invalid = Saisissez un nom sans barre oblique
snippets-name-taken = Ce nom est déjà utilisé
snippets-confirm-delete = Supprimer { $name } ? Cette action est irréversible.
snippets-empty = Rien ici pour l'instant
snippet-save = Enregistrer
edit = Modifier
# Short help under a field of the snippet form.
snippet-hint = { $hint ->
    [name] Affiché dans la palette de commandes. Unique dans son emplacement.
    [command] Entrée passe à la ligne. Écrivez {"{{"}nom{"}}"} là où une valeur est demandée.
    [description] Affichée à côté du nom et cherchée avec lui.
    [tags] Des mots pour retrouver le snippet par sujet.
    [credits] Auteur, URL et e-mail sont facultatifs : ils créditent un snippet partagé.
   *[params] Trouvés dans la commande. La valeur par défaut est présélectionnée quand la valeur est demandée, et l'aide s'affiche sous le champ.
}
snippet-params-hint = Les paramètres sont les noms entre doubles accolades dans la commande.
snippet-notice-duplicate = { $name } est déjà défini par un fichier précédent : celui-ci est ignoré.
snippet-notice-unused = Le paramètre { $param } de { $snippet } n'est pas utilisé dans la commande.
snippet-label = { $label ->
    [name] Nom
    [category] Catégorie
    [command] Commande
    [description] Description
    [tags] Étiquettes (séparées par des virgules)
    [author] Auteur
    [url] URL
    [mail] E-mail
    [params] Paramètres
    [param-default] Valeur par défaut
   *[param-help] Aide
}
open-settings = Paramètres
quit = Quitter Graphene
quit-quick-terminal = Quitter le quick terminal
restart-graphene = Redémarrer Graphene
toggle-help = Aide
show-shortcuts = Raccourcis clavier
show-welcome = Page d'accueil
show-onboarding = Premiers pas

## Settings window

settings-section = { $section ->
    [language] Langue
    [font] Police
    [window] Fenêtre
    [scrollback] Historique
    [blocks] Blocs
    [history] Historique des blocs
    [cursor] Curseur
    [effects] Effets
    [selection] Sélection
    [tabs] Onglets
    [presentation] Présentation
    [theme] Thème
    [keyboard] Clavier
    [triggers] Triggers
    [notifications] Notifications
    [quick-terminal] Quick terminal
    [help] Aide
    [snippets] Snippets
    [ssh] SSH
    [profiles] Profils
    [layouts] Layouts
    [links] Liens
    [hints] Hints
    [secrets] Secrets
   *[updates] Mises à jour
    [assistant] Assistant IA
}
# Titre d'un groupe de sections dans la barre latérale des réglages.
settings-sidebar-group = { $group ->
    [appearance] Apparence
    [terminal] Terminal
    [automation] Clavier et automatisation
    [sessions] Sessions
   *[application] Application
}
settings-field = { $field ->
    [language] Langue
    [font-family] Famille
    [font-size] Taille
    [font-line-height] Interligne
    [font-letter-spacing] Espacement des caractères
    [font-ligatures] Ligatures
    [font-features] Fonctionnalités OpenType
    [font-bold-family] Police du gras
    [font-bold-style] Style du gras
    [font-italic-family] Police de l'italique
    [font-italic-style] Style de l'italique
    [font-bold-italic-family] Police du gras italique
    [font-bold-italic-style] Style du gras italique
    [startup-mode] Taille de la fenêtre
    [window-startup] Au démarrage
    [default-layout] Layout par défaut
    [window-width] Largeur
    [window-height] Hauteur
    [padding] Marge intérieure
    [background-opacity] Opacité du fond
    [window-progress] Afficher la progression des programmes
    [on-close] À la fermeture d'une fenêtre
    [remote-control] Autoriser le pilotage
    [scrollback-lines] Lignes conservées
    [standard-marks] Blocs par les marques standard
    [subshell-integration] Intégrer les sous-shells
    [history-enabled] Enregistrer l'historique
    [history-max-size-mb] Taille maximale (Mio)
    [history-max-age-days] Âge maximal (jours)
    [blocks-show-duration] Durée
    [blocks-show-exit-code] Code de retour
    [blocks-show-start-time] Heure de lancement
    [blocks-rerun-button] Bouton « Relancer »
    [blocks-copy-command-button] Bouton « Copier la commande »
    [blocks-copy-output-button] Bouton « Copier la sortie »
    [blocks-menu-button] Bouton du menu
    [blocks-failure-dashes] Bande en tirets
    [cursor-shape] Forme
    [cursor-blinking] Clignotement
    [effects-cursor] Effet du curseur
    [effects-window] Effet de fenêtre
    [effects-window-scope] Zone de l'effet de fenêtre
    [effects-animated] Animer vos shaders
    [effects-reduced-motion] Réduire les animations
    [keyboard-ime] Méthode de saisie (IME)
    [keyboard-sequence-timeout] Délai entre les touches d'une séquence (ms)
    [keyboard-key-hints-delay] Délai avant l'aide des touches (ms)
    [word-separators] Séparateurs de mots
    [program-write] Écritures du presse-papiers par les programmes
    [confirm-paste] Confirmer les collages de plusieurs lignes
    [tab-position] Emplacement
    [tab-icons] Icônes des programmes
    [theme-follow] Suivre l'apparence du système
    [theme-name] Thème
    [theme-light] Thème clair
    [theme-dark] Thème sombre
    [theme-minimum-contrast] Contraste minimal
    [updates-check] Rechercher les mises à jour
    [updates-interval] Intervalle de recherche
    [updates-whats-new] Afficher les nouveautés après une mise à jour
    [notifications-program] Notifications des programmes
    [notifications-command-finished] Signaler la fin d'une commande longue
    [notifications-command-threshold] Seuil d'une commande longue (secondes)
    [notifications-bell] Signaler la sonnerie du terminal
    [notifications-burst-count] Notifications d'affilée avant limitation
    [notifications-per-second] Notifications par seconde ensuite (0 : sans limite)
    [quick-terminal-enabled] Activer le quick terminal
    [quick-terminal-hotkey] Raccourci global
    [quick-terminal-edge] Bord de l'écran
    [quick-terminal-size] Taille (% de l'écran)
    [quick-terminal-screen] Écran
    [quick-terminal-animation] Durée du glissement (ms)
    [quick-terminal-hide-on-focus-loss] Masquer à la perte du focus
    [help-tips] Astuces et explications
    [presentation-text-size] Taille du texte (%)
    [presentation-show-keys] Afficher les touches pressées
    [presentation-mute-notifications] Couper les notifications
    [presentation-mask-secrets] Masquer les secrets
    [snippets-project] Charger les snippets des projets
    [ssh-integration] Intégration
    [default-profile] Profil par défaut
    [file-paths] Chemins de fichiers cliquables
   *[quick-terminal-autostart] Démarrer avec la session
    [ai-enabled] Activer l'assistant
    [ai-provider] Fournisseur par défaut
}
# Title of a group of fields in a section of the settings window.
settings-group = { $group ->
    [layout-list] Layouts
    [profile-list] Profils
    [rules] Règles
    [built-in-triggers] Triggers prêts à l’emploi
    [own-triggers] Vos triggers
    [startup] Démarrage
    [appearance] Apparence
    [effects] Effets
    [closing] Fermeture
    [remote-control] Pilotage
    [clipboard] Presse-papiers
    [triggers] Déclencheurs
    [limits] Limites
    [display] Affichage
    [hosts] Hôtes
    [history-state] État
    [font-faces] Gras et italique
    [font-fallback] Polices de secours
    [history-hosts] Hôtes SSH enregistrés
    [history-commands] Commandes exclues
    [history-directories] Dossiers exclus
    [open-rules] Règles d’ouverture
    [hint-patterns] Motifs personnalisés
    [secret-rules] Règles de détection
   *[behavior] Comportement
    [providers] Fournisseurs
    [failed-blocks] Blocs en échec
}
# Ligne sous chaque champ de la fenêtre des réglages : son effet et sa valeur par défaut.
# $default : valeur par défaut d'un champ numérique, formatée pour la langue.
settings-field-hint = { $field ->
    [language] Langue des menus, de la palette et des réglages. Par défaut : celle du système.
    [font-family] Police du texte du terminal. Par défaut : la police monospace du système.
    [font-size] Taille du texte du terminal, en points. Par défaut : { $default }.
    [font-line-height] Hauteur d'une ligne, en multiple de la taille de police, de 1 à 2. Par défaut : { $default }.
    [font-letter-spacing] Pixels ajoutés entre les caractères, ou retirés si négatif, de -2 à 10. Par défaut : { $default }.
    [font-ligatures] -> ou === en un seul symbole, si la police le permet. Par défaut : activé.
    [font-features] Fonctionnalités OpenType de la police, comme zero ou ss01. Par défaut : aucune.
    [font-bold-family] Police du texte en gras. Par défaut : la police du terminal.
    [font-bold-style] Graisse et pente du texte en gras. Par défaut : Bold.
    [font-italic-family] Police du texte en italique. Par défaut : la police du terminal.
    [font-italic-style] Graisse et pente du texte en italique. Par défaut : Italic.
    [font-bold-italic-family] Police du texte en gras italique. Par défaut : la police du terminal.
    [font-bold-italic-style] Graisse et pente du texte en gras italique. Par défaut : Bold Italic.
    [startup-mode] Taille d'une nouvelle fenêtre. Par défaut : taille configurée.
    [window-startup] Ce que Graphene ouvre à son lancement. Par défaut : fenêtre vide.
    [default-layout] Layout ouvert au lancement si Fenêtre › Au démarrage demande un layout. Par défaut : aucun.
    [window-width] Largeur d'une nouvelle fenêtre, en pixels. Par défaut : { $default }.
    [window-height] Hauteur d'une nouvelle fenêtre, en pixels. Par défaut : { $default }.
    [padding] Espace autour du texte, en pixels. Par défaut : { $default }.
    [background-opacity] De 0 (transparent) à 1 (opaque). Par défaut : { $default }.
    [window-progress] Progression dans les onglets et la barre des tâches. Par défaut : activé.
    [on-close] Ce que la fermeture d'une fenêtre fait des programmes encore lancés. Par défaut : demander.
    [remote-control] La commande graphene ctl peut lister les fenêtres, onglets et panneaux. Par défaut : activé.
    [scrollback-lines] Lignes d'historique gardées par chaque panneau. Par défaut : { $default }.
    [standard-marks] Les shells sans l'intégration, même dans un shell intégré (kubectl exec), découpent des blocs avec leurs marques OSC 133 et indiquent leur répertoire avec OSC 7. Par défaut : activé.
    [subshell-integration] Un bash, zsh ou fish tapé dans un shell de Graphene, ou ouvert avec sudo, su, docker ou podman, garde des blocs de commandes complets, l'historique et le répertoire. Par défaut : activé.
    [history-enabled] Commandes et sorties, chiffrées sur cet ordinateur, secrets reconnus masqués. Par défaut : désactivé.
    [history-max-size-mb] Au-delà, les blocs les plus anciens sont supprimés. Par défaut : { $default }.
    [history-max-age-days] Les blocs plus anciens sont supprimés. Par défaut : { $default }.
    [blocks-show-duration] Durée d'exécution dans l'en-tête du bloc, dès 1 s. Par défaut : activé.
    [blocks-show-exit-code] Code de retour d'une commande en échec dans l'en-tête. Par défaut : activé.
    [blocks-show-start-time] Heure de lancement de la commande, avec la date avant aujourd'hui. Par défaut : activé.
    [blocks-rerun-button] Relance la commande du bloc survolé. Par défaut : activé.
    [blocks-copy-command-button] Copie la commande du bloc survolé. Par défaut : activé.
    [blocks-copy-output-button] Copie la sortie du bloc survolé. Par défaut : activé.
    [blocks-menu-button] Ouvre le menu du bloc survolé. Par défaut : activé.
    [blocks-failure-dashes] Met en tirets la bande d'une commande en échec. Par défaut : activé.
    [cursor-shape] Forme du curseur ; les programmes peuvent la changer. Par défaut : bloc.
    [cursor-blinking] Fait clignoter le curseur ; les programmes peuvent le changer. Par défaut : désactivé.
    [effects-cursor] Anime le curseur du texte. Par défaut : désactivé.
    [effects-window] Change l'aspect de la fenêtre. Par défaut : désactivé.
    [effects-window-scope] Partie de la fenêtre couverte par l'effet. Par défaut : texte du terminal.
    [effects-animated] Redessine vos shaders en continu. Par défaut : désactivé.
    [effects-reduced-motion] Coupe toutes les animations. Par défaut : désactivé.
    [keyboard-ime] Saisit par la méthode d'entrée du système : texte CJK, emoji. Par défaut : activé.
    [keyboard-sequence-timeout] Temps pour taper la touche suivante d'une séquence ; 0 attend sans limite. Défaut : { $default }.
    [keyboard-key-hints-delay] Attente avant d'afficher les suites d'une séquence ou d'un mode. Défaut : { $default }.
    [word-separators] Caractères qui terminent un mot lors d'un double-clic.
    [program-write] Ce qu'un programme qui copie du texte peut faire, depuis le panneau actif de la fenêtre qui a le focus. Par défaut : autoriser.
    [confirm-paste] Demande avant de coller plusieurs lignes dans un programme qui les exécuterait une à une. Par défaut : activé.
    [tab-position] Bord de la fenêtre où se trouve la barre d'onglets. Par défaut : en haut.
    [tab-icons] Affiche sur chaque onglet une icône du programme de son panneau actif. Une icône choisie pour un onglet reste affichée. Par défaut : activé.
    [theme-follow] Passe d'un thème clair à un thème sombre avec le système. Par défaut : désactivé.
    [theme-name] Thème du terminal et de l'interface. Par défaut : Graphene Night.
    [theme-light] Thème utilisé quand le système est en mode clair.
    [theme-dark] Thème utilisé quand le système est en mode sombre.
    [theme-minimum-contrast] Corrige le texte du terminal trop peu lisible sur son fond. Par défaut : désactivé.
    [updates-check] Interroge GitHub sur les nouvelles versions. Par défaut : activé.
    [updates-interval] Temps entre deux vérifications. Par défaut : automatique, toutes les 24 heures.
    [updates-whats-new] Liste les changements après une mise à jour, hors ligne. Par défaut : activé.
    [notifications-program] Affiche les notifications envoyées par les programmes. Par défaut : activé.
    [notifications-command-finished] Prévient quand une longue commande se termine. Par défaut : activé.
    [notifications-command-threshold] Les commandes plus courtes sont ignorées. Par défaut : { $default }.
    [notifications-bell] Change la sonnerie du terminal en notification. Par défaut : désactivé.
    [notifications-burst-count] Notifications qu'un panneau peut envoyer d'un coup. Par défaut : { $default }.
    [notifications-per-second] Rythme des notifications au-delà de ce nombre. Par défaut : { $default }.
    [quick-terminal-enabled] Autorise Graphene à lancer le quick terminal. Par défaut : désactivé.
    [quick-terminal-hotkey] L'affiche ou le masque depuis toute application. Sous Wayland, le bureau vous demande de le confirmer et peut utiliser une autre touche. Par défaut : aucun.
    [quick-terminal-edge] Bord de l'écran d'où il glisse. Par défaut : en haut.
    [quick-terminal-size] Sa hauteur, ou sa largeur depuis un bord latéral. Par défaut : { $default }.
    [quick-terminal-screen] Écran où il s'affiche. Par défaut : l'écran sous le pointeur de la souris.
    [quick-terminal-animation] Durée du glissement ; 0 pour aucun. Par défaut : { $default }.
    [quick-terminal-hide-on-focus-loss] Le masque quand une autre fenêtre prend le focus. Par défaut : activé.
    [help-tips] Quelques astuces, et les commandes en échec expliquées. Par défaut : activé.
    [presentation-text-size] Texte des panneaux en mode présentation ; 100 garde sa taille. Par défaut : { $default }.
    [presentation-show-keys] Raccourcis et touches spéciales en mode présentation, jamais le texte tapé. Par défaut : activé.
    [presentation-mute-notifications] Ni notification de bureau ni badge en mode présentation. Par défaut : activé.
    [presentation-mask-secrets] Secrets reconnus remplacés par des puces en mode présentation. La détection ne trouve pas tous les secrets. Par défaut : activé.
    [snippets-project] Lit .graphene/snippets ici et au-dessus. Par défaut : activé.
    [ssh-integration] Blocs de commande sur les hôtes joints par ssh. Par défaut : en cache.
    [default-profile] Profil des panes ouverts sans profil, pris dans le dossier profiles. Par défaut : aucun.
    [file-paths] Les chemins de fichiers existants affichés s’ouvrent dans votre éditeur, à la bonne ligne. Activé par défaut.
   *[quick-terminal-autostart] Le lance masqué à l'ouverture de la session. Par défaut : désactivé.
    [ai-enabled] Demander à un modèle d’expliquer, corriger ou proposer une commande. Par défaut : désactivé.
    [ai-provider] Fournisseur avec lequel commence une conversation. Par défaut : le premier.
}
choice-effect = { $effect ->
   *[off] Aucun
    [glide] Glissement
    [fade] Fondu
    [crt] Écran cathodique
}
choice-window-scope = { $scope ->
   *[terminal] Texte du terminal
    [interface] Panneaux et barres aussi
    [window] Fenêtre entière
}
effect-file = Fichier…
not-a-shader-file = Saisissez le chemin d'un fichier .wgsl
effects-guide = Les effets et vos shaders dans le guide
system-monospace = Monospace du système
no-profile = Aucun
no-layout = Aucun
active-screen = Écran sous le pointeur de la souris
primary-screen = Écran principal
unknown-keys = Clés inconnues
key-at-line = { $key } (ligne { $line })
fix-file-by-hand = Le fichier est illisible : corrigez-le à la main. Les paramètres restent désactivés d'ici là.
quick-terminal-unavailable-on-wayland = Le quick terminal a besoin de XWayland sous Wayland, et aucun n'est disponible
quick-terminal-disabled = Activez-le pour modifier les réglages ci-dessous. Prend effet au prochain démarrage de Graphene.
cannot-save = Impossible d'enregistrer la modification : { $error }
not-a-number = Saisissez un nombre
not-a-whole-number = Saisissez un nombre entier
at-least = Doit valoir au moins { $min }
at-most = Doit valoir au plus { $max }

## Keyboard shortcuts

add-shortcut = Ajouter
add-shortcut-hint = Ajouter un raccourci
change-shortcut = Modifier
remove-shortcut = Supprimer ce raccourci
no-shortcut = Aucun raccourci
# $value: the default value of the setting, as its control shows it.
reset-to-default = Rétablir la valeur par défaut ({ $value })
modified-only = Modifiés seulement
no-modified-settings = Aucun paramètre ne diffère de sa valeur par défaut.
no-modified-shown = Aucun paramètre modifié à afficher dans cette section.
reset-section = Rétablir la section…
# $names: the names of the modified settings of the section, separated by commas.
confirm-reset-section = Rétablir la valeur par défaut de ces paramètres : { $names } ?
reset-section-confirm = Rétablir
default-on = activé
default-off = désactivé
default-empty = vide
press-shortcut = Appuyez sur un raccourci · Échap pour annuler
press-keys = Appuyez sur les touches · Entrée pour valider · Échap pour annuler
already-used-by = { $shortcut } : Déjà utilisé par { $action }
# $shortcut: the captured keys, $other: the sequence they overlap with.
sequence-conflict = { $shortcut } entre en conflit avec { $other } : un raccourci ne peut pas aussi commencer une séquence
replace = Remplacer
filter-actions = Filtrer les actions
no-action-matches = Aucune action ne correspond
search-shortcut = Rechercher un raccourci
no-action-for-shortcut = Aucune action n'utilise ce raccourci
action-group = { $group ->
    [tabs] Onglets
    [panes] Panneaux
    [clipboard] Presse-papiers
    [blocks] Blocs
    [scroll] Défilement et recherche
    [font] Police
   *[application] Application
}
action-group-count = { action-group } ({ $count })
settings-shortcuts-title = Raccourcis clavier
unfold-all = Tout déplier
fold-all = Tout replier

## Theme editor

theme-editor = Éditeur de thème
theme-editor-intro = Modifiez les couleurs de vos propres thèmes. Les thèmes intégrés ne sont pas modifiables : dupliquez-en un pour obtenir une copie modifiable.
theme-colors-hint = Cliquez sur une pastille pour choisir une couleur, ou saisissez ou collez son code #rrggbb. Chaque changement est enregistré aussitôt dans le fichier du thème.
invalid-hex-color = Saisissez une couleur au format #rrggbb
open-themes-folder = Ouvrir le dossier des thèmes
import-theme = Importer un thème…
theme-import = Import de thème
theme-import-intro = Reprenez un fichier de thème d'iTerm2, Kitty, Alacritty ou Ghostty. Ses couleurs s'affichent dans l'éditeur de thème ci-dessous, et rien n'est écrit avant l'enregistrement.
theme-import-preview = Pas encore enregistré : le terminal prend les couleurs de ce thème importé jusqu'à l'enregistrement ou l'annulation.
theme-import-name = Nom du thème
theme-import-save = Enregistrer
theme-import-colors-hint = Cliquez sur une pastille pour choisir une couleur, ou saisissez ou collez son code #rrggbb. Rien n'est écrit avant l'enregistrement.
theme-import-taken = Vous avez déjà un thème nommé { $name }. Remplacez-le, ou saisissez un autre nom.
theme-import-built-in = { $name } est un thème intégré : saisissez un autre nom.
theme-import-replace = Remplacer
theme-import-read-error = Impossible de lire le fichier : { $error }
theme-import-too-large = Ce fichier dépasse 1 Mio : ce n'est pas un thème.
theme-import-syntax-error = Ce fichier n'est pas un thème valide : { $error }
theme-import-no-colors = Ce fichier n'a ni couleur de fond ni couleur de texte : Graphene ne peut pas l'importer comme thème.
theme-import-unsupported-color = { $key } : la couleur { $value } n'est pas prise en charge et a été laissée de côté.
theme-import-include = Le fichier inclus { $file } n'est pas lu.
theme-import-more-warnings = { $count ->
    [one] { $count } autre élément a été laissé de côté.
   *[other] { $count } autres éléments ont été laissés de côté.
}
edited-theme = Thème à modifier
duplicate = Dupliquer
rename = Renommer
delete = Supprimer
new-theme-name = Nouveau nom
confirm = Valider
confirm-delete-theme = Supprimer le thème { $name } ? Son fichier est effacé.
built-in-theme = Ce thème intégré n'est pas modifiable. Cliquez sur Dupliquer pour en créer une copie modifiable.
keep-text-color = Garder la couleur du texte
theme-color-group = { $group ->
    [terminal] Couleurs du terminal
    [normal] Couleurs ANSI normales
    [bright] Couleurs ANSI vives
   *[interface] Couleurs de l'interface
}
theme-color = { $key ->
    [foreground] Texte
    [background] Fond
    [cursor] Curseur
    [cursor-text] Texte sous le curseur
    [selection-background] Fond de la sélection
    [selection-foreground] Texte sélectionné
    [normal-black] Noir normal
    [normal-red] Rouge normal
    [normal-green] Vert normal
    [normal-yellow] Jaune normal
    [normal-blue] Bleu normal
    [normal-magenta] Magenta normal
    [normal-cyan] Cyan normal
    [normal-white] Blanc normal
    [bright-black] Noir vif
    [bright-red] Rouge vif
    [bright-green] Vert vif
    [bright-yellow] Jaune vif
    [bright-blue] Bleu vif
    [bright-magenta] Magenta vif
    [bright-cyan] Cyan vif
    [bright-white] Blanc vif
    [tab-bar-background] Fond de la barre d'onglets
    [tab-active-background] Fond de l'onglet actif
    [tab-active-text] Texte de l'onglet actif
    [tab-inactive-text] Texte des onglets inactifs
    [pane-border] Bordure des panneaux
    [pane-broadcast] Barre de titre des panneaux diffusés
    [palette-background] Fond de la palette de commandes
    [palette-text] Texte de la palette de commandes
    [palette-match] Lettres trouvées dans la palette
    [palette-selection-background] Sélection dans la palette
    [banner-background] Fond du bandeau
    [banner-text] Texte du bandeau
    [search-match-background] Occurrences de la recherche
    [hint-label-foreground] Texte des étiquettes
    [hint-label-background] Fond des étiquettes
    [hint-target-background] Fond des cibles
    [hint-checked-background] Fond des cibles cochées
   *[search-current-background] Occurrence courante de la recherche
}
theme-name-error = { $error ->
    [empty] Saisissez un nom
    [invalid] Un nom ne peut pas contenir / ou \ ni commencer par un point
   *[taken] Un thème porte déjà ce nom
}

## Help panel

help-back = Précédent
help-forward = Suivant
help-online = Ouvrir cette page en ligne
help-search = Rechercher dans le guide
help-no-results = Aucun résultat
help-learn-more = En savoir plus
help-light-theme = Passer au thème clair
help-dark-theme = Passer au thème sombre
help-clear-search = Effacer la recherche
# $count: sections the search found, at least 1.
help-results = { $count ->
    [one] 1 résultat
   *[other] { $count } résultats
}
help-shortcuts-intro = Tous les raccourcis tels qu'ils sont réglés, vos changements compris.
help-filter-shortcuts = Filtrer par nom ou par touche
help-edit-shortcuts = Modifier
help-no-shortcut = Aucun raccourci
help-or = ou
help-shortcuts-guide = Les raccourcis dans le guide
# $group: a group of the cheat sheet whose keys cannot be changed.
help-sheet-group = { $group ->
    [prompt] À l'invite
   *[palette] Dans la palette de commandes
}
# $key: keys of the prompt or of the command palette, in the cheat sheet.
help-sheet-key = { $key ->
    [word] Début du mot précédent / suivant
    [delete-word] Effacer le mot avant / après le curseur
    [line] Début / fin de la ligne
    [buffer] Début / fin d'une commande sur plusieurs lignes
    [select-char] Étendre la sélection d'un caractère
    [select-line] Étendre la sélection d'une ligne
    [select-to-line] Étendre la sélection jusqu'au début / à la fin de la ligne
    [select-word] Étendre la sélection jusqu'au début / à la fin d'un mot
    [select-all] Sélectionner toute la ligne de commande
    [new-line] Nouvelle ligne, sans lancer la commande
    [palette-choose] Choisir une entrée
    [palette-run] Lancer l'entrée
    [palette-split-host] Ouvrir l'hôte SSH à droite / en dessous
    [palette-help] Ouvrir l'aide de l'entrée
   *[palette-close] Fermer la palette
}

## Command palette

palette-placeholder = Tapez une commande, un onglet ou un panneau
# Titres des groupes de la palette de commandes, à côté de ceux des actions (action-group).
palette-recent = Récentes
palette-snippets = Snippets
palette-launch = Profils et layouts
palette-modes = Modes
palette-bookmarks = Marque-pages
palette-hosts = Hôtes SSH
# $host: a host name of the SSH configuration, or a destination such as user@server.
connect-host = Se connecter à { $host }
# Foot of the command palette, after the keys opening the selected SSH host.
palette-host-tab = Nouvel onglet
palette-host-right = À droite
palette-host-down = En dessous
secret-answer = La grande question sur la vie, l'univers et le reste
secret-author = marmotz sur GitHub
secret-graphene = Graphene
tab-entry = Onglet { $tab } : { $title }
pane-entry = Onglet { $tab } > panneau { $pane } : { $title }
action-description = { $action ->
    [new-window] Ouvre une autre fenêtre, dans le dossier du panneau actif.
    [toggle-fullscreen] Fait remplir l'écran à la fenêtre, ou lui rend sa taille.
    [toggle-presentation-mode] Agrandit le texte des panneaux pour montrer la fenêtre, ou le remet.
    [reopen-closed] Rouvre le dernier onglet ou panneau fermé, avec des shells neufs.
    [new-tab] Ouvre un onglet après le dernier, avec un nouveau shell.
    [close-tab] Ferme l'onglet et ses panneaux, après confirmation si un programme tourne.
    [rename-tab] Donne à l'onglet un nom à vous à la place de son titre.
    [tab-color-red] Teinte l'onglet avec le rouge du thème.
    [tab-color-green] Teinte l'onglet avec le vert du thème.
    [tab-color-yellow] Teinte l'onglet avec le jaune du thème.
    [tab-color-blue] Teinte l'onglet avec le bleu du thème.
    [tab-color-magenta] Teinte l'onglet avec le magenta du thème.
    [tab-color-cyan] Teinte l'onglet avec le cyan du thème.
    [tab-color-custom] Teinte l'onglet avec une couleur saisie en #rrggbb.
    [tab-color-default] Rend à l'onglet son apparence par défaut.
    [tab-icon-shell] Affiche sur l'onglet l'icône représentant un terminal, quel que soit le programme lancé.
    [tab-icon-editor] Affiche sur l'onglet l'icône représentant un crayon, quel que soit le programme lancé.
    [tab-icon-ssh] Affiche sur l'onglet l'icône représentant un globe, quel que soit le programme lancé.
    [tab-icon-docker] Affiche sur l'onglet l'icône représentant un conteneur, quel que soit le programme lancé.
    [tab-icon-kubernetes] Affiche sur l'onglet l'icône représentant un cube, quel que soit le programme lancé.
    [tab-icon-git] Affiche sur l'onglet l'icône représentant une branche, quel que soit le programme lancé.
    [tab-icon-python] Affiche sur l'onglet l'icône représentant Python, quel que soit le programme lancé.
    [tab-icon-rust] Affiche sur l'onglet l'icône représentant Rust, quel que soit le programme lancé.
    [tab-icon-javascript] Affiche sur l'onglet l'icône représentant JavaScript, quel que soit le programme lancé.
    [tab-icon-java] Affiche sur l'onglet l'icône représentant une tasse de café, quel que soit le programme lancé.
    [tab-icon-database] Affiche sur l'onglet l'icône représentant une base de données, quel que soit le programme lancé.
    [tab-icon-build] Affiche sur l'onglet l'icône représentant un marteau, quel que soit le programme lancé.
    [tab-icon-packages] Affiche sur l'onglet l'icône représentant un paquet, quel que soit le programme lancé.
    [tab-icon-files] Affiche sur l'onglet l'icône représentant un dossier, quel que soit le programme lancé.
    [tab-icon-pager] Affiche sur l'onglet l'icône représentant un livre, quel que soit le programme lancé.
    [tab-icon-monitor] Affiche sur l'onglet l'icône représentant une jauge, quel que soit le programme lancé.
    [tab-icon-network] Affiche sur l'onglet l'icône représentant un signal, quel que soit le programme lancé.
    [tab-icon-assistant] Affiche sur l'onglet l'icône représentant un robot, quel que soit le programme lancé.
    [tab-icon-program] Affiche sur l'onglet l'icône représentant un engrenage, quel que soit le programme lancé.
    [tab-icon-automatic] Suit de nouveau le programme du panneau actif.
    [new-tab-group] Place l'onglet dans un nouveau groupe, sous le nom que vous saisissez.
    [remove-tab-from-group] Sort l'onglet de son groupe.
    [rename-tab-group] Renomme le groupe de l'onglet.
    [collapse-tab-group] Masque les onglets du groupe derrière son étiquette.
    [ungroup-tabs] Dissout le groupe ; ses onglets restent.
    [tab-group-color-red] Donne au groupe le rouge du thème.
    [tab-group-color-green] Donne au groupe le vert du thème.
    [tab-group-color-yellow] Donne au groupe le jaune du thème.
    [tab-group-color-blue] Donne au groupe le bleu du thème.
    [tab-group-color-magenta] Donne au groupe le magenta du thème.
    [tab-group-color-cyan] Donne au groupe le cyan du thème.
    [tab-group-color-custom] Donne au groupe la valeur #rrggbb saisie.
    [close-pane] Ferme le panneau, après confirmation si un programme tourne.
    [split-right] Divise le panneau en deux, le nouveau à droite.
    [split-down] Divise le panneau en deux, le nouveau en dessous.
    [next-tab] Affiche l'onglet suivant de la barre d'onglets.
    [previous-tab] Affiche l'onglet précédent de la barre d'onglets.
    [next-pane] Donne le clavier au panneau suivant de l'onglet.
    [previous-pane] Donne le clavier au panneau précédent de l'onglet.
    [focus-pane-left] Donne le clavier au panneau de gauche.
    [focus-pane-right] Donne le clavier au panneau de droite.
    [focus-pane-up] Donne le clavier au panneau du haut.
    [focus-pane-down] Donne le clavier au panneau du bas.
    [resize-pane-left] Déplace le bord du panneau vers la gauche.
    [resize-pane-right] Déplace le bord du panneau vers la droite.
    [resize-pane-up] Déplace le bord du panneau vers le haut.
    [resize-pane-down] Déplace le bord du panneau vers le bas.
    [toggle-zoom] Affiche le panneau sur tout l'onglet, ou le remet en place.
    [toggle-broadcast-all] Envoie ce que vous tapez à tous les panneaux de l'onglet, ou arrête.
    [toggle-pane-private] Garde les commandes du panneau hors de l'historique de blocs, ou arrête.
    [toggle-tab-private] Garde les commandes de tous les panneaux de l'onglet hors de l'historique de blocs, ou arrête.
    [equalise-panes] Donne la même taille à tous les panneaux de l'onglet.
    [detach-pane] Déplace le panneau dans un onglet à lui.
    [copy] Copie la sélection, ou le bloc sélectionné, dans le presse-papiers.
    [paste] Colle le texte du presse-papiers dans le panneau.
    [copy-command] Copie la commande du bloc sélectionné, ou du dernier.
    [copy-output] Copie la sortie du bloc sélectionné, ou du dernier.
    [export-block] Ouvre une fenêtre pour copier les blocs sélectionnés, ou le dernier, en Markdown, HTML, texte ANSI ou image.
    [compare-blocks] Montre ce qui diffère entre les sorties des deux blocs sélectionnés, dans un onglet à part.
    [compare-previous] Montre ce qui a changé depuis l'exécution précédente de la même commande dans le bloc sélectionné (ou le dernier), d'après l'historique des blocs quand le panneau n'en a pas.
    [mark-for-compare] Marque le bloc sélectionné (ou le dernier), pour en comparer un autre avec lui.
    [compare-with-marked] Montre ce qui diffère entre le bloc marqué et le bloc sélectionné (ou le dernier).
    [previous-block] Sélectionne le bloc de commande au-dessus.
    [next-block] Sélectionne le bloc de commande en dessous.
    [select-all-blocks] Sélectionne tous les blocs terminés et la commande en cours.
    [clear-block-selection] Désélectionne les blocs sélectionnés.
    [toggle-fold] Replie la sortie du bloc sélectionné (ou du dernier), ou la déplie.
    [toggle-fold-all] Replie tous les blocs terminés, ou les déplie tous.
    [toggle-structured-view] Affiche la sortie du bloc sélectionné (ou du dernier) en arbre ou en tableau, ou revient à son texte.
    [toggle-filter] Filtre la sortie du bloc sélectionné (ou du dernier) par des étapes texte ou regex, ou revient à son texte.
    [watch-block] Relance la commande d'un bloc à chaque changement de fichier.
    [stop-watch] Arrête de relancer un bloc à chaque changement de fichier.
    [rerun-block] Relance la commande du bloc sélectionné, ou du dernier.
    [ssh-reconnect] Relance la commande ssh de la dernière connexion en échec ou coupée.
    [toggle-bookmark] Marque le bloc sélectionné (ou le dernier), ou retire son signet. Les blocs marqués restent quand l'historique est plein.
    [name-bookmark] Nomme le signet du bloc sélectionné (ou du dernier), en le marquant au besoin.
    [previous-bookmark] Sélectionne le bloc marqué au-dessus.
    [next-bookmark] Sélectionne le bloc marqué en dessous.
    [list-bookmarks] Liste les blocs marqués du volet, pour aller à l’un d’eux.
    [open-search] Cherche un texte dans l'historique du panneau.
    [open-history] Retrouve les anciennes commandes et leur sortie dans l’historique des blocs.
    [hints] Étiquette les URL, identifiants et nombres à l'écran, pour les copier, les ouvrir ou les insérer.
    [copy-mode] Déplace un curseur dans l’historique au clavier.
    [copy-left] Mode copie : déplace le curseur d’un caractère à gauche.
    [copy-right] Mode copie : déplace le curseur d’un caractère à droite.
    [copy-up] Mode copie : déplace le curseur d’une ligne vers le haut.
    [copy-down] Mode copie : déplace le curseur d’une ligne vers le bas.
    [copy-word-next] Mode copie : déplace le curseur au mot suivant.
    [copy-word-previous] Mode copie : déplace le curseur au mot précédent.
    [copy-word-end] Mode copie : déplace le curseur à la fin du mot.
    [copy-line-start] Mode copie : déplace le curseur au début de la ligne.
    [copy-line-end] Mode copie : déplace le curseur à la fin de la ligne.
    [copy-first-non-blank] Mode copie : déplace le curseur au premier caractère de la ligne.
    [copy-page-up] Mode copie : déplace le curseur d’une page vers le haut dans son bloc.
    [copy-page-down] Mode copie : déplace le curseur d’une page vers le bas dans son bloc.
    [copy-block-start] Mode copie : déplace le curseur au début de son bloc.
    [copy-block-end] Mode copie : déplace le curseur à la fin de son bloc.
    [copy-select] Mode copie : commence ou abandonne une sélection de caractères.
    [copy-select-lines] Mode copie : commence ou abandonne une sélection de lignes entières.
    [copy-select-block] Mode copie : commence ou abandonne une sélection en rectangle.
    [copy-extend-left] Mode copie : sélectionne en se déplaçant d'un caractère à gauche.
    [copy-extend-right] Mode copie : sélectionne en se déplaçant d'un caractère à droite.
    [copy-extend-up] Mode copie : sélectionne en montant d'une ligne.
    [copy-extend-down] Mode copie : sélectionne en descendant d'une ligne.
    [create-trigger] Crée un trigger depuis le texte sélectionné, avec sa première ligne comme motif.
    [scroll-page-up] Remonte d'une page, dans le bloc sélectionné ou l'historique.
    [scroll-page-down] Descend d'une page, dans le bloc sélectionné ou l'historique.
    [scroll-line-up] Remonte d'une ligne, dans le bloc sélectionné ou l'historique.
    [scroll-line-down] Descend d'une ligne, dans le bloc sélectionné ou l'historique.
    [move-tab-left] Déplace l'onglet actif d'un cran vers la gauche.
    [move-tab-right] Déplace l'onglet actif d'un cran vers la droite.
    [move-tab-to-new-window] Déplace l'onglet actif vers sa propre fenêtre, ses programmes continuant de tourner.
    [move-tab-to-window] Déplace l'onglet actif vers une autre fenêtre, ses programmes continuant de tourner.
    [scroll-to-top] Va tout en haut de l'historique.
    [scroll-to-bottom] Revient en bas de l'historique, à l'invite.
    [font-size-increase] Agrandit le texte du panneau.
    [font-size-decrease] Réduit le texte du panneau.
    [font-size-reset] Remet le panneau à la taille de police configurée.
    [font-size-reset-all] Remet tous les panneaux à la taille de police configurée.
    [open-settings] Règle Graphene dans une fenêtre à part, sans éditer de fichier.
    [toggle-help] Ouvre le guide à côté du terminal, ou le ferme.
    [toggle-assistant] Ouvre l'assistant à côté du terminal, ou le ferme.
    [assistant-explain] Demande à l’assistant d’expliquer la sélection, ou la commande sélectionnée ou la dernière.
    [assistant-fix] Demande à l’assistant de corriger la commande en échec, sélectionnée ou la dernière.
    [assistant-suggest] Demande à l’assistant une commande à partir de votre description.
    [show-shortcuts] Liste tous les raccourcis par groupe, tels qu'ils sont réglés.
    [show-welcome] Ouvre l'aide sur la page d'accueil : les fonctions clés en un coup d'œil.
    [show-onboarding] Ouvre la fenêtre des premiers pas affichée au premier lancement.
    [changelog] Ouvre l'aide sur le journal des versions : ce que chaque version a changé, de la plus récente à la première.
    [quit] Ferme la fenêtre, après confirmation si un programme tourne.
    [restart] Redémarre Graphene sur la version installée, en gardant les programmes des fenêtres.
   *[quit-quick-terminal] Arrête le quick terminal au lieu de le cacher.
}
palette-help = Aide
mode-resize = Redimensionner
mode-panes = Panneaux
mode-tabs = Onglets
mode-scroll = Défilement
mode-copy = Copie
switch-to-mode = Mode : { $name }
enter-mode = Entrer dans le mode { $name }
exit-mode = Quitter le mode
modes-title = Modes
modes-hint = Des touches simples qui remplacent les raccourcis jusqu’à Échap.
new-mode = Nouveau mode
mode-shortcut = Raccourcis pour entrer dans ce mode
mode-name = Nom
mode-name-error = { $error ->
    [empty] Saisissez un nom
    [invalid] Lettres sans accent, chiffres et « _ » uniquement
   *[taken] Un mode porte déjà ce nom
}
leave-after = Quitter ensuite
add-mode-key = Ajouter une touche pour…
# $name: the name of the mode.
confirm-delete-mode = Supprimer le mode « { $name } » ? Les touches qui y entrent sont aussi retirées.
restore = Rétablir
# Astuces contextuelles : l'étiquette au-dessus du titre, le titre et le texte de chaque astuce.
tip-badge = Astuce
tip-title = { $tip ->
    [create-split] Deux programmes côte à côte
    [split] Organisez vos panneaux
    [long] Chaque commande est un bloc
    [tabs] Allez directement à un onglet
    [search] Cherchez plutôt que défiler
    [hints] Mode hints
   *[palette] Toutes les actions au même endroit
}
tip-text = { $tip ->
    [create-split] Divisez le panneau pour lancer un autre shell à côté de celui-ci. Faites glisser le séparateur entre eux pour partager la place.
    [split] Faites glisser un panneau par sa barre de titre pour le déplacer ailleurs dans la fenêtre ou sur un onglet. Agrandissez-en un à tout l'onglet un moment, ou tapez dans tous à la fois.
    [long] Sa sortie est mise à part : passez d'un bloc à l'autre, repliez une longue sortie qui gêne, ou copiez seulement ce que la commande a affiché.
    [tabs] Les neuf premiers onglets ont chacun leur raccourci. La palette de commandes trouve aussi un onglet ou un panneau par son nom.
    [search] La recherche trouve n'importe quel texte dans l'historique du panneau, surligne chaque résultat et vous mène de l'un à l'autre.
    [hints] Chaque adresse, chemin, identifiant ou nombre à l'écran a une lettre. Tapez-la, puis choisissez : c copier, o ouvrir, i insérer. Espace en coche plusieurs. Échap quitte. Cette bulle ne s'affiche qu'une fois.
   *[palette] La palette de commandes liste toutes les actions avec leur raccourci : tapez quelques lettres pour en trouver une et la lancer.
}
# Avant les touches de la palette de commandes, pour une action sans raccourci à elle.
tip-via-palette = Palette

## Encart en bas à droite des panneaux
presentation-started = Le mode présentation est activé.
presentation-started-masked = Le mode présentation est activé. Les secrets sont masqués, mais la détection ne les trouve pas tous.
paste-cleaned = Des caractères de contrôle ont été retirés du texte collé.
program-copied = Un programme a copié du texte dans le presse-papiers.
tab-not-moved = L'onglet n'a pas pu être déplacé.
tab-left-detached = L'onglet n'a pas pu s'ouvrir dans l'autre fenêtre. Il est gardé dans une fenêtre détachée.
program-copy-refused = Un programme n'a pas été autorisé à écrire dans le presse-papiers.
copied = Le texte a été copié dans le presse-papiers.
copy-failed = Le texte n’a pas pu être copié : { $error }
image-not-copied = L’image n’a pas pu être copiée : { $error }
paste-refused = Non collé : une boîte est ouverte sur la fenêtre.
address-refused = Non ouverte, { $reason ->
    [remote-file] un fichier d’une autre machine
    [no-scheme] une adresse sans schéma
   *[scheme] un type d’adresse non pris en charge
} : { $address }
address-not-opened = L’adresse n’a pas été ouverte : une boîte est ouverte sur la fenêtre.
path-refused = Non inséré, le chemin n’est pas en UTF-8 ou contient un caractère de contrôle : { $name }
shell-not-started = Le shell n’a pas pu démarrer : { $error }
editor-not-started = L’éditeur { $name } n’a pas pu démarrer : { $error }
file-not-written = Impossible d’écrire { $file } : { $error }
command-not-inserted = Commande non insérée. { $reason }
command-not-run = Commande non exécutée. { $reason }

## Version log page of the help panel
whats-new-title = Journal des versions
whats-new-since = Nouveautés depuis la version { $version }
whats-new-all = Voir tout l'historique
whats-new-all-changes = Tous les changements sur GitHub
change-group = { $kind ->
    [feature] Nouveautés
    [breaking] Changements incompatibles
    [removed] Suppressions
    [deprecated] Obsolescences
    [change] Changements
    [performance] Performances
    [security] Sécurité
   *[fix] Correctifs
}
fixes-count = { $count ->
    [one] 1 correctif
   *[other] { $count } correctifs
}

## Close confirmation dialog

confirm-close-title = { $target ->
    [pane] Fermer ce panneau ?
    [tab] Fermer cet onglet ?
    [quick-terminal] Quitter le quick terminal ?
    [restart] Redémarrer Graphene ?
   *[window] Fermer la fenêtre ?
}
programs-running = { $count ->
    [one] { $programs } est toujours en cours d'exécution
   *[other] { $count } programmes sont toujours en cours d'exécution : { $programs }
}
close = Fermer
# La fenêtre des premiers pas, affichée au premier lancement.
onboarding-title = Premiers pas
onboarding-theme = Thème
onboarding-theme-hint = Choisissez les couleurs. Le terminal derrière change aussitôt.
onboarding-font = Police
onboarding-font-hint = La police du terminal et sa taille.
onboarding-shortcuts = Raccourcis clés
onboarding-shortcuts-hint = De quoi s'y retrouver. La palette de commandes trouve tout le reste.
onboarding-help = Astuces et assistant
onboarding-help-hint = Ce qui vous aide pendant que vous travaillez.
onboarding-assistant = Assistant (facultatif)
onboarding-assistant-hint = Interrogez un modèle sur vos commandes, dans un panneau à côté du terminal. Testez votre fournisseur, puis enregistrez-le pour le garder.
onboarding-open-help = Ouvrir l'aide
onboarding-previous = Précédent
onboarding-next = Suivant
onboarding-finish = Terminer
onboarding-skip = Passer
cancel = Annuler
keep-in-background = Garder en arrière-plan
stop-all = Tout arrêter
dont-ask-again = Ne plus demander

## Dialogue avant un collage de plusieurs lignes

# $count : les lignes du texte.
paste-dialog-title = { $count ->
    [one] Coller { $count } ligne ?
   *[other] Coller { $count } lignes ?
}
paste-dialog-message = Le programme risque d'exécuter chaque ligne dès sa réception.
clipboard-dialog-title = Un programme veut copier
clipboard-dialog-message = Ce texte remplacera le contenu du presse-papiers.
open-links-dialog-title = { $count ->
    [one] Ouvrir cette adresse ?
   *[other] Ouvrir ces { $count } adresses ?
}
open-links-dialog-message = L'application prévue pour ce type d'adresse la recevra.
# $count : les lignes que l'aperçu ne montre pas.
preview-more-lines = { $count ->
    [one] + { $count } ligne
   *[other] + { $count } lignes
}

ssh-dialog-title = Intégration shell sur { $host }
ssh-dialog-origin = Demandé depuis { $host }
ssh-dialog-message = Blocs de commande sur cet hôte. Le choix est mémorisé ; Échap connecte sans.
ssh-keep-cache = Garder en cache
ssh-no-trace = Sans trace
# A host reached by ssh without command blocks. $host: user@host, $detail: a shell name.
ssh-unsupported = Blocs indisponibles sur { $host } : { $reason ->
    [shell] shell { $detail } non pris en charge
    [base64] base64 est absent
    [write] les scripts n’ont pas pu être écrits
   *[package] scripts d’intégration invalides
}
ssh-disable = Désactiver

## Card of a tmux control pane, the one tmux -CC runs in

# $name: the tmux session.
tmux-session = Session tmux { $name }
# Title of the card until tmux answers.
tmux-connecting = Connexion à tmux…
tmux-host = Hôte
# Label of the number of windows of the session.
tmux-windows = Fenêtres
tmux-hint = Détacher laisse la session et ses programmes tourner dans tmux. Ne forcez la sortie que si tmux ne répond plus.
tmux-detach = Détacher
# The button after a click, until tmux leaves.
tmux-detaching = Détachement…
tmux-force-exit = Forcer la sortie
# Banner. $version: the version of tmux.
tmux-too-old = tmux { $version } est trop ancien pour tmux -CC : la version 3.2 ou plus récente est requise
# Banner of a snippet or a hint not inserted. $text: the part of it showing its hidden characters.
hidden-characters-refused = Non inséré, caractères cachés : { $text }
tmux-unreadable = La version de tmux est illisible : tmux -CC demande la version 3.2 ou plus récente
# Tooltip of a tmux tab. $session: the tmux session, $host: the machine it runs on.
tmux-tab = Session tmux { $session } sur { $host }
# Written in a pane of tmux where tmux -CC is started again.
tmux-nested = tmux -CC ne fonctionne pas dans un pane tmux : lancez tmux sans -CC

## Icône des fenêtres gardées en arrière-plan

reopen = Rouvrir
windows-in-background = { $count ->
    [one] Une fenêtre gardée en arrière-plan
   *[other] { $count } fenêtres gardées en arrière-plan
}

## Update banner

update-available = Graphene { $tag } est disponible
open-release = Voir la version
ignore-version = Ignorer cette version

## Banner of a newer version installed while Graphene runs

version-installed = Graphene { $version } est installé
restart = Redémarrer

## Bandeau d'une fenêtre qui fait tourner ses programmes elle-même

local-programs = Les programmes de cette fenêtre s'arrêteront à sa fermeture
local-programs-refused = Les programmes s'arrêteront avec cette fenêtre, { $reason ->
    [symlink] lien symbolique refusé
    [not-a-directory] ce n'est pas un dossier
   *[other-owner] dossier d'un autre utilisateur refusé
} : { $dir }

## Desktop notifications

command-finished = Commande terminée
command-failed = Commande échouée (code { $code })
bell = Sonnerie
show-pane = Afficher le panneau
duration-seconds = { $s } s
duration-minutes = { $s ->
    [0] { $min } min
   *[other] { $min } min { $s } s
}
duration-hours = { $min ->
    [0] { $h } h
   *[other] { $h } h { $min } min
}

## Comparison tab

compare-blocks = Comparer les sorties
compare-previous-run = Comparer à l'exécution précédente
mark-for-compare = Marquer pour comparaison
compare-with-marked = Comparer avec le bloc marqué
compare-no-previous-run = Aucune exécution précédente de cette commande dans ce panneau.
compare-no-recorded-run = Aucune exécution précédente de cette commande dans ce panneau ni dans l'historique des blocs.
compare-secrets-hidden = Un côté vient de l'historique des blocs, qui masque les secrets : ils sont masqués des deux côtés.
compare-marked = Bloc marqué pour comparaison.
compare-tab = Diff : { $command }
compare-tab-unnamed = Diff
compare-older = Ancien
compare-newer = Récent
compare-no-command = Aucune commande
compare-succeeded = Réussie
compare-computing = Comparaison…
compare-identical = Les deux sorties sont identiques.
compare-identical-noise = Les deux sorties sont identiques, aux dates, durées et identifiants près.
compare-folded = { $count } lignes identiques
compare-unified = Unifiée
compare-side-by-side = Côte à côte
compare-swap = Inverser les côtés
compare-copy = Copier le diff
compare-ignore-noise = Ignorer dates, durées, identifiants
compare-previous = Précédent
compare-previous-tip = Écart précédent (p)
compare-next = Suivant
compare-next-tip = Écart suivant (n)

## Export window

export-block = Exporter le bloc…
# $count: selected blocks exported, two or more.
export-blocks = Exporter les { $count } blocs…
# $count: blocks exported.
export-title = { $count ->
    [one] Exporter un bloc
   *[other] Exporter { $count } blocs
}
# $format: what the blocks are exported as.
export-format = { $format ->
    [html] HTML
    [ansi] Texte ANSI
    [png] Image PNG
   *[markdown] Markdown
}
export-mask-secrets = Masquer les secrets
export-mask-identity = Masquer mon identité
export-mask-hint = La détection ne trouve pas tout : vérifiez l’aperçu avant de partager.
export-mask-selection = Masquer la sélection
export-mark-restore = Cliquer pour l’afficher
export-mark-hide = Cliquer pour la masquer à nouveau
export-picture-corrections = Pour corriger ce qui est masqué, choisissez un format texte : l’image suit.
# $max: longest side of a picture, in pixels.
export-too-large = L’image dépasserait les { $max } pixels que la carte graphique sait dessiner. Exportez moins de blocs, ou choisissez un format texte.
# $error: what went wrong, from the system.
export-picture-failed = Impossible de dessiner l’image : { $error }
export-copy-failed = Échec de la copie : { $error }
export-save = Enregistrer…
export-save-failed = Impossible d’enregistrer le fichier : { $error }

## History window
history-window-title = Historique des blocs
history-window-search = Chercher dans les commandes et les sorties
history-window-failed-only = En échec seulement
history-window-this-folder = Ce dossier seulement
history-window-all-hosts = Tous les hôtes
history-window-local-host = Ce poste
history-window-period = { $period ->
    [day] 24 dernières heures
    [week] 7 derniers jours
    [month] 30 derniers jours
    [quarter] 90 derniers jours
   *[any] Toute période
}
history-window-count = { $count ->
    [one] { $count } bloc
   *[other] { $count } blocs
}
history-window-count-more = Les { $count } blocs les plus récents
history-window-loading = Lecture de l’historique…
history-window-empty = Rien d’enregistré pour l’instant.
history-window-no-match = Aucun bloc ne correspond.
history-window-exit = code { $code }
history-window-interrupted = interrompue
restored-output = ── Sortie d’avant la fermeture du panneau ──
restored-output-hint = Activez l’historique des blocs pour conserver la sortie des onglets et panneaux rouverts.
history-window-turn-on = Activer
history-window-locked = Le trousseau est verrouillé : l’historique ne peut pas être lu.
history-window-start-over = Effacer et repartir…
history-window-start-over-confirm = Effacer et repartir
history-window-reinsert = Réinsérer
history-window-reinsert-hint = Place la commande à l’invite sans l’exécuter (Entrée)
history-window-copy = Copier
history-window-copy-command = Commande
history-window-copy-output = Sortie
history-window-copy-both = Commande et sortie
history-window-export = Exporter…
history-window-compare = Comparer
history-window-erase = Effacer
history-window-erase-block = Ce bloc…
history-window-erase-period = Blocs de cette période…
history-window-erase-block-ask = Effacer ce bloc ? Cette action est irréversible.
history-window-erase-period-ask = Effacer les blocs de cette période qui correspondent à la recherche et aux filtres ? Cette action est irréversible.
history-window-erase-confirm = Effacer
history-window-erase-failed = Les blocs n’ont pas pu être effacés.

## Program run by -E

program-exited = { $exit ->
    [code] Programme terminé (code { $value }). Appuyez sur une touche pour fermer.
    [signal] Programme terminé (signal { $value }). Appuyez sur une touche pour fermer.
   *[unknown] Programme terminé. Appuyez sur une touche pour fermer.
}

## Configuration errors

config-syntax = syntaxe invalide : { $detail }
config-cannot-read = impossible de lire le fichier : { $detail }
config-cannot-read-theme = impossible de lire le thème : { $detail }
config-cannot-write = impossible d'écrire le fichier : { $detail }
config-no-config-dir = impossible de trouver le chemin du fichier de configuration
config-unknown-key = clé inconnue `{ $path }`
config-must-be-table = `{ $path }` doit être une table
config-must-be-table-list = `{ $path }` doit être une liste de tables : écrivez `[[{ $path }]]`
config-unknown-profile = `profiles.default` : aucun profil nommé « { $name } »
config-unknown-profile-theme = aucun thème nommé « { $name } » : les couleurs de la fenêtre restent
config-keybindings-moved = raccourcis clavier déplacés dans { $file }
config-invalid-value = valeur invalide pour `{ $path }` : { $reason ->
    [not-a-number] ce n'est pas un nombre
    [not-negative] doit être un nombre positif ou nul
    [at-least] doit valoir au moins { $min }
    [greater-than-zero] doit être supérieur à 0
    [not-empty] ne doit pas être vide
    [not-string] doit être une chaîne
    [direction] « right » ou « down » attendu
    [ratio] un nombre entre 0 et 1 attendu
    [tab-tables] des tables [[tab]] attendues
    [group-tables] des tables [[group]] attendues
    [duplicate-group] un autre groupe porte déjà ce nom
    [unknown-group] aucun [[group]] ne s'appelle « { $name } »
    [invalid-feature] fonctionnalité invalide "{ $item }", attendu "tag", "+tag", "-tag" ou "tag=N" avec un tag de 4 caractères ASCII
    [font-style] style « { $style } » inconnu, attendu une graisse comme « Regular » ou « Bold », suivie ou non de « Italic » ou « Oblique »
    [empty-screen] ne doit pas être vide, attendu "active", "primary" ou un nom d'écran
    [unknown-modifier] modificateur inconnu "{ $modifier }" dans "{ $shortcut }"
    [missing-key] touche manquante dans "{ $shortcut }"
    [unknown-key-name] touche inconnue "{ $key }" dans "{ $shortcut }"
    [unknown-action] action inconnue "{ $action }"
    [sequence-prefix] une touche ne peut pas être à la fois un raccourci et le début d'une séquence : « { $shortcut } »
    [escape-reserved] « Escape » annule les séquences et les modes, on ne peut pas l'y lier
    [sequence-in-mode] un mode n'accepte que des touches seules
    [unknown-mode] mode inconnu « { $mode } »
    [mode-name] un nom de mode ne contient que des lettres sans accent, des chiffres et « _ »
    [color-not-string] texte "#rrggbb" attendu
    [not-a-color] `{ $text }` n'est pas une couleur "#rrggbb"
    [not-a-tab-color] `{ $text }` n'est ni red, green, yellow, blue, magenta, cyan ni une couleur "#rrggbb"
    [variable-name] n'est pas un nom de variable
    [header-name] ce n’est pas un nom d’en-tête HTTP
    [header-reserved] Graphene écrit lui-même cet en-tête
    [header-secret] sa valeur est secrète et ne peut pas être écrite en clair
    [header-value] uniquement des caractères sans accent sur une ligne
    [header-twice] cet en-tête est déjà défini, quelle que soit sa casse
    [model-list] une liste de tables, chacune avec un name et au besoin images = true ou false
    [model-twice] ce modèle est déjà dans la liste
    [header-list] une liste de noms d’en-têtes est attendue
    [font-size] une taille de { $min } à { $max }, ou une chaîne signée comme "+2"
    [number-range] un nombre de { $min } à { $max }
    [not-one-of] valeur invalide « { $value } », valeurs possibles : { $expected }
    [provider-name] un nom de fournisseur ne contient que des lettres sans accent, des chiffres, « - » et « _ »
    [base-url] une adresse https:// sans nom d'utilisateur, « ? » ni « # » attendue
    [remote-http] http n'est accepté que vers cet ordinateur, utilisez https
   *[detail] { $detail }
}
config-out-of-range = `{ $path }` : { $value } est hors de l'intervalle { $min } à { $max }, { $used } est utilisé
config-above-maximum = `{ $path }` : { $value } dépasse le maximum, { $max } est utilisé
config-unknown-interval = `{ $path }` : valeur invalide "{ $value }", valeurs possibles : { $expected } ; "{ $used }" est utilisé
config-effect-shader = `{ $path }` : shader invalide : { $message } ; aucun effet n'est utilisé
config-unknown-effect = `{ $path }` : valeur invalide "{ $value }", valeurs possibles : { $expected } ou un chemin .wgsl ; "{ $used }" est utilisé
config-unknown-ssh-mode = `{ $path }` : valeur invalide "{ $value }", valeurs possibles : { $expected } ; "{ $used }" est utilisé
config-unknown-ssh-host-mode = `{ $path }` : valeur invalide "{ $value }", valeurs possibles : { $expected } ; entrée ignorée
config-unknown-theme = thème inconnu `{ $name }`, `{ $fallback }` est utilisé
config-theme-not-found = thème inconnu `{ $name }`
config-invalid-theme-name = nom de thème invalide `{ $name }`
config-theme-exists = un thème nommé `{ $name }` existe déjà
config-hotkey-no-key = le raccourci global "{ $hotkey }" n'a pas de touche sur ce système
config-hotkey-taken = le raccourci global "{ $hotkey }" est déjà utilisé par une autre application
config-hotkey-failed = impossible d'enregistrer le raccourci global : { $detail }
config-hotkey-no-portal = ce bureau n'a pas de portail pour les raccourcis globaux : liez `graphene --quick-toggle` à "{ $hotkey }" dans ses raccourcis clavier
config-hotkey-refused = le bureau n'a pas accordé le raccourci global "{ $hotkey }" : liez plutôt `graphene --quick-toggle` dans ses raccourcis clavier
more-config-errors = { $more ->
    [one] { $first } (+{ $more } autre)
   *[other] { $first } (+{ $more } autres)
}
config-key-ignored = { $error }, ignorée
view-settings = Voir

## Settings lists

language-auto = Langue du système
choice-cursor-shape = { $shape ->
   *[block] Bloc
    [beam] Barre
    [underline] Soulignement
}
choice-side = { $side ->
   *[top] En haut
    [bottom] En bas
    [left] À gauche
    [right] À droite
}
choice-startup-mode = { $mode ->
   *[default] Taille configurée
    [maximized] Maximisée
    [remember] Taille de la dernière fenêtre
}
choice-window-startup = { $mode ->
    [session] Dernière session
    [layout] Layout par défaut
    [picker] Demander
   *[fresh] Fenêtre vide
}
choice-on-close = { $choice ->
   *[ask] Demander
    [keep] Garder les programmes en arrière-plan
    [stop] Arrêter les programmes
}
choice-minimum-contrast = { $choice ->
   *[off] Désactivé
    [readable] Lisible (4,5:1)
    [strong] Fort (7:1)
}
choice-program-write = { $choice ->
   *[allow] Autoriser
    [ask] Demander
    [deny] Refuser
}
choice-update-interval = { $interval ->
   *[auto] Automatique
    [hours-6] Toutes les 6 heures
    [hours-12] Toutes les 12 heures
    [hours-24] Toutes les 24 heures
    [days-2] Tous les 2 jours
    [days-3] Tous les 3 jours
    [week-1] Toutes les semaines
}
choice-ssh-mode = { $mode ->
   *[cache] En cache sur l'hôte
    [ephemeral] Sans trace
    [ask] Demander pour chaque nouvel hôte
    [off] Désactivée
}
ssh-host-placeholder = utilisateur@hôte ou hôte
ssh-host-new = Nouvelle exception
ssh-host-add = Ajouter
ssh-host-remove = Supprimer cette exception
ssh-hosts-empty = Aucune exception : tous les hôtes suivent le mode ci-dessus.
ssh-hosts-hint = Exceptions au mode ci-dessus. utilisateur@hôte l'emporte sur hôte.
history-state-off = Désactivé : rien n'est enregistré.
history-state-starting = Ouverture de l'historique…
history-state-active = Activé : les commandes terminées sont enregistrées.
history-state-paused = En pause : le trousseau est verrouillé. { $count ->
    [one] { $count } bloc attend
   *[other] { $count } blocs attendent
} en mémoire.
history-no-keychain = Indisponible : aucun trousseau système (GNOME Keyring, KWallet, KeePassXC…). Rien n'est écrit sans lui.
history-locked = Non activé : le trousseau est resté verrouillé.
history-key-missing = Indisponible : le trousseau n'a pas la clé de l'historique enregistré. Effacez tout pour repartir.
history-failed = Indisponible : { $detail }
history-size = Taille occupée : { $size } Mio
history-unlock = Déverrouiller
history-retry = Réessayer
history-erase-ask = Tout effacer…
history-erase-all = Tout effacer
history-erase-confirm = Effacer tous les blocs enregistrés ? Cette action est irréversible.
history-erase-cancel = Annuler
terminal-font = Police du terminal
default-style = Par défaut ({ $style })
font-fallback-hint = Essayées dans cet ordre pour les caractères absents de la police du terminal, avant les polices du système.
font-fallback-empty = Aucune police de secours : le système en choisit une pour les caractères absents.
font-fallback-add = Ajouter une police
font-fallback-remove = Retirer cette police
history-hosts-hint = Les commandes locales sont enregistrées. Ajoutez un hôte distant pour enregistrer aussi les siennes, écrit comme dans ses blocs.
history-hosts-empty = Aucun hôte : rien d'un shell distant n'est enregistré.
history-host-add = Ajouter un hôte
history-host-invalid = Non enregistré : écrivez-le sous la forme user@host.
history-commands-hint = Lignes de commande à ne pas enregistrer. * remplace n'importe quel texte.
history-commands-empty = Aucune commande exclue.
history-command-add = Ajouter une commande
history-directories-hint = Les commandes lancées dans ces dossiers, sous-dossiers compris, ne sont pas enregistrées. ~ est votre dossier personnel.
history-directories-empty = Aucun dossier exclu.
history-directory-add = Ajouter un dossier
history-directory-invalid = Non enregistré : saisissez un chemin complet, ou commençant par ~/.
history-entry-remove = Retirer cette entrée
open-rules-hint = Commande qui ouvre un fichier selon son extension, la première règle qui correspond gagne. {"{file}"}, {"{line}"} et {"{column}"} sont remplacés.
open-rules-empty = Aucune règle : Graphene choisit l’application.
open-rule-extensions = Extensions
open-rule-command = Commande
open-rule-mode = Où
open-rule-add = Ajouter une règle
open-rule-remove = Supprimer cette règle
open-rule-needs-extensions = Non enregistrée : indiquez au moins une extension.
open-rule-needs-command = Non enregistrée : indiquez une commande.
open-rule-open-quote = Non enregistrée : un guillemet n’est pas fermé.
hint-patterns-hint = Le texte reconnu par un motif reçoit aussi une étiquette. Même syntaxe que la recherche par expression régulière.
hint-patterns-empty = Aucun motif : seules les cibles intégrées reçoivent une étiquette.
hint-pattern-name = Nom
hint-pattern-regex = Expression régulière
hint-pattern-add = Ajouter un motif
hint-pattern-remove = Supprimer le motif
hint-pattern-needs-name = Donnez un nom au motif.
hint-pattern-needs-regex = Donnez une expression régulière au motif.
hint-pattern-invalid = Expression régulière non valide.
hint-pattern-matches-empty = Cette expression accepte un texte vide.
secret-rules-hint = Ce que ces règles reconnaissent est masqué dans les exports, dans l'historique et dans ce qui est envoyé à l'assistant. Le secret est le groupe nommé v, d, s, od ou os, sinon toute la correspondance. Aucune règle ne trouve tout.
secret-rules-own = Vos règles
secret-rules-built-in = Règles fournies
secret-rule-new = Nouvelle règle
secret-rule-name = Nom
secret-rule-ignore = Valeurs à ignorer
secret-rule-ignore-hint = Un secret que cette expression trouve reste en clair. Vide pour n'en ignorer aucun.
secret-rule-ignore-invalid = Expression des valeurs à ignorer non valide.
secret-rule-regex = Expression régulière
secret-rule-add = Ajouter une règle
secret-rule-remove = Supprimer la règle
secret-rule-reset = Rétablir
secret-rule-needs-name = Donnez un nom à la règle.
secret-rule-name-taken = Une autre règle porte ce nom.
secret-rule-needs-regex = Donnez une expression régulière à la règle.
secret-rule-invalid = Expression régulière non valide.
secret-rule-matches-empty = Cette expression correspond à un texte vide.
choice-open-mode = { $mode ->
    [pane] Dans un panneau
    [external] Hors de Graphene
   *[auto] Automatique
}
save-as-layout = Enregistrer comme layout
open-layout-named = Ouvrir le layout { $name }
new-tab-with-profile = Nouvel onglet : { $name }
split-right-with-profile = Scinder à droite : { $name }
split-down-with-profile = Scinder en bas : { $name }
default-profile-entry = { $name } (par défaut)
layouts-and-profiles = Layouts et profils
replace-layout-title = Remplacer le layout « { $name } » ?
replace-layout-message = Son fichier est réécrit avec les onglets de cette fenêtre.
config-unknown-layout = aucun layout nommé « { $name } »
config-unknown-layout-profile = aucun profil nommé « { $name } » : le panneau s'ouvre sans lui
config-layout-not-opened = le layout « { $name } » n'a pu ouvrir aucun panneau
config-invalid-layout-name = « { $name } » ne peut pas nommer un layout : ni /, ni \\, ni point au début
config-rule-expected-condition = { $path }, colonne { $column } : condition attendue. La règle est ignorée
config-rule-unknown-field = { $path }, colonne { $column } : champ « { $name } » inconnu : user, host, dir ou command. La règle est ignorée
config-rule-expected-operator = { $path }, colonne { $column } : ==, !=, ~ ou !~ attendu. La règle est ignorée
config-rule-expected-string = { $path }, colonne { $column } : chaîne entre guillemets attendue. La règle est ignorée
config-rule-unterminated-string = { $path }, colonne { $column } : guillemet fermant manquant. La règle est ignorée
config-rule-expected-parenthesis = { $path }, colonne { $column } : ) attendue. La règle est ignorée
config-rule-unexpected = { $path }, colonne { $column } : « { $character } » inattendu. La règle est ignorée
config-rule-too-deep = { $path }, colonne { $column } : trop de parenthèses imbriquées. La règle est ignorée
config-rule-missing-key = { $path } : la règle n’a pas de « { $key } » et est ignorée
config-open-rule-extensions = `{ $path }` : une liste non vide d’extensions de fichier est attendue ; la règle est ignorée
config-open-rule-command = `{ $path }` : une commande est attendue ; la règle est ignorée
config-open-rule-quote = `{ $path }` : un guillemet n’est pas fermé ; la règle est ignorée
config-open-rule-mode = `{ $path }` : valeur « { $value } » non valide, attendu : { $expected } ; la règle est ignorée
config-hint-pattern-missing-key = { $path } : le motif n’a pas de « { $key } » et il est ignoré
config-hint-pattern-name = `{ $path }` : un nom est attendu ; le motif est ignoré
config-hint-pattern-regex = `{ $path }` : expression régulière non valide ; le motif est ignoré
config-hint-pattern-empty = `{ $path }` : l’expression régulière accepte un texte vide ; le motif est ignoré
config-secret-rule-missing-key = { $path } : la règle de secret n'a pas de « { $key } » et est ignorée
config-secret-rule-name = `{ $path }` : un nom est attendu ; la règle de secret est ignorée
config-secret-rule-regex = `{ $path }` : expression régulière non valide ; la règle de secret est ignorée
config-secret-rule-empty = `{ $path }` : l'expression régulière correspond à un texte vide ; la règle de secret est ignorée
config-secret-rule-ignore = `{ $path }` : expression non valide ; la règle de secret est ignorée
config-secret-rule-enabled = `{ $path }` : true ou false est attendu ; la règle de secret est ignorée
config-unknown-provider = `ai.provider` : aucun fournisseur nommé « { $name } »
config-provider-missing-key = `{ $path }` : le fournisseur n'a pas de « { $key } » et est ignoré
config-provider-unused-key = `{ $path }` : un fournisseur de type « { $type } » n'utilise pas cette clé ; elle est ignorée
config-api-key-in-file = `{ $path }` : une clé d'API ne s'écrit pas dans ce fichier et est ignorée ; enregistrez-la dans le trousseau du système, ou donnez le nom d'une variable d'environnement dans `api_key_env`
config-no-default-layout = aucun layout par défaut n’est défini

layout-editor = { $label ->
    [new] Nouveau layout
    [save-window] Enregistrer la fenêtre…
    [no-layouts] Aucun layout. Créez-en un, ou enregistrez la fenêtre ouverte.
    [broken] Ce fichier contient des erreurs : corrigez-les à la main pour le modifier ici.
    [name-taken] Un layout porte déjà ce nom
    [add-tab] Ajouter un onglet
    [remove-tab] Supprimer l’onglet
    [move-tab-left] Déplacer l’onglet à gauche
    [move-tab-right] Déplacer l’onglet à droite
    [tab-title] Titre de l’onglet
    [tab-title-example] ex. : api
    [tab-shown] Affiché à l’ouverture du layout
    [hint] Cliquez sur un pane pour le modifier, glissez une bordure pour le redimensionner.
    [split-right] Scinder à droite
    [split-down] Scinder en bas
    [remove-pane] Supprimer le pane
    [pane-profile] Profil
    [default-pane-profile] Profil par défaut
    [pane-active] Pane actif
    [no-group] Aucun groupe
    [new-group-name] Nom d'un nouveau groupe
    [group-name] Nom du groupe
    [group-color] Couleur du groupe
    [group-collapsed] Replié à l'ouverture
   *[shell] Shell
}
confirm-delete-layout = Supprimer le layout « { $name } » ?

profile-editor = { $label ->
    [command] Commande
    [command-example] ex. ssh prod
    [command-unterminated] Un guillemet n’est pas fermé
    [directory] Répertoire
    [directory-example] ex. ~/work
    [environment] Variables d’environnement
    [variable-name] Nom
    [variable-value] Valeur
    [theme] Thème
    [window-theme] Thème de la fenêtre
    [font-family] Police
    [global-font] Police des réglages
    [font-size] Taille de police
    [line-height] Interligne
    [letter-spacing] Espacement des caractères
    [fallback-fonts] Polices de secours
    [global-value] Valeur des réglages
    [custom-value] Personnalisé
    [line-height-invalid] Saisissez un nombre de 1 à 2
    [letter-spacing-invalid] Saisissez un nombre de -2 à 10
    [global-size] Taille des réglages
    [points] Points
    [relative] Relative à la taille
    [size-invalid] Saisissez une taille de 6 à 72, ou un écart comme +2 ou -1
    [colors] Couleurs
    [add-color] Ajouter une couleur
    [tab-color] Couleur d'onglet
    [no-tab-color] Aucune couleur
    [tab-color-hint] Teinte les onglets dont le panneau actif utilise ce profil. Une couleur donnée à l'onglet l'emporte.
    [remove] Retirer
    [add] Ajouter
    [new] Nouveau profil
    [new-name] Nom du profil
    [no-profiles] Aucun profil. Créez-en un pour choisir ce que ses panneaux lancent et leur apparence.
    [rules-hint] Changez l’apparence d’un panneau selon ce qui s’y exécute. Toutes les règles vérifiées s’appliquent ; la plus haute l’emporte quand deux posent la même valeur.
    [no-rules] Aucune règle.
    [condition-example] ex. user == "root"
    [new-rule] Nouvelle règle
    [add-rule] Ajouter
    [move-up] Monter
    [move-down] Descendre
   *[remove-rule] Supprimer cette règle
}
confirm-delete-profile = Supprimer le profil « { $name } » ?
profile-name-error = { $error ->
    [empty] Saisissez un nom
    [invalid] Un nom ne peut pas contenir / ou \ ni commencer par un point
   *[taken] Un profil porte déjà ce nom
}
trigger-preset-errors = Erreurs
trigger-preset-warnings = Avertissements
trigger-preset-build-finished = Compilation ou tests terminés
trigger-preset-password = Demande de mot de passe
trigger-preset-description = { $preset ->
    [errors] Surligne en rouge les lignes d’erreur.
    [warnings] Surligne en jaune les lignes d’avertissement.
    [build-finished] Vous notifie à la fin d’une compilation ou de tests.
   *[password] Vous notifie quand une commande demande un mot de passe.
}
trigger-highlights-match = Surligne la correspondance ({ $color ->
    [red] rouge
    [yellow] jaune
    [green] vert
    [blue] bleu
    [magenta] magenta
   *[cyan] cyan
})
trigger-highlights-line = Surligne la ligne ({ $color ->
    [red] rouge
    [yellow] jaune
    [green] vert
    [blue] bleu
    [magenta] magenta
   *[cyan] cyan
})
trigger-notifies = Notifie
trigger-bookmarks = Pose un signet sur le bloc
trigger-does-nothing = Ne fait rien
triggers-empty = Aucun trigger à vous pour l'instant.
triggers-guide = Comment écrire un trigger
confirm-delete-trigger = Supprimer le trigger « { $name } » ?
trigger-add = Ajouter un trigger
trigger-edit = Modifier
trigger-customize = Personnaliser
trigger-editor-new = Nouveau trigger
trigger-editor-existing = Modifier le trigger
trigger-name = Nom
trigger-pattern = Motif
trigger-regex = Regex
trigger-case-sensitive = Casse
trigger-invalid-regex = Expression régulière invalide
trigger-highlight = Surligner
trigger-notify = Notifier
trigger-bookmark = Poser un signet
trigger-save = Enregistrer
trigger-preview-title = Aperçu
trigger-preview-none = Aucune sortie à prévisualiser
trigger-highlight-mode = { $mode ->
    [match] Correspondance
   *[line] Ligne
}
trigger-color = { $color ->
    [red] Rouge
    [yellow] Jaune
    [green] Vert
    [blue] Bleu
    [magenta] Magenta
   *[cyan] Cyan
}
trigger-preview-count = { $count ->
    [one] { $count } correspondance dans les blocs récents
   *[other] { $count } correspondances dans les blocs récents
}
trigger-preview-capped = Plus de { $count } correspondances dans les blocs récents
config-trigger-missing-key = { $path } : le trigger n'a pas de « { $key } » et est ignoré
config-trigger-text = `{ $path }` : un texte non vide est attendu ; le trigger est ignoré
config-trigger-boolean = `{ $path }` : true ou false est attendu ; le trigger est ignoré
config-trigger-regex = `{ $path }` : expression régulière invalide ; le trigger est ignoré
config-trigger-preset-key = `{ $path }` : un trigger intégré garde la sienne ; la clé est ignorée
config-trigger-unknown = `{ $path }` : valeur « { $value } » invalide, valeurs attendues : { $expected } ; le trigger est ignoré

## Assistant

toggle-assistant = Assistant
assistant-explain = Expliquer avec l’assistant
assistant-fix = Corriger avec l’assistant
assistant-suggest = Proposer une commande
assistant-ask-about = Poser une question à l’assistant
assistant-title = Assistant
assistant-local = local
assistant-remote = distant
assistant-checking = vérification…
assistant-no-provider = Aucun fournisseur n'est configuré. Ajoutez-en un dans les réglages, sous Assistant IA.
assistant-you = Vous
assistant-default-model = Modèle par défaut
assistant-sent = Contenu envoyé
assistant-will-send = Contenu à envoyer
assistant-history = Messages précédents, envoyés aussi
assistant-send-clear = Envoyer [secret { $number }] en clair
assistant-secrets-hint = La détection ne repère pas tous les secrets.
assistant-also-sends = La commande envoie aussi : { $list }.
assistant-addition-email = l'e-mail de votre compte
assistant-addition-directory = un dossier de travail
assistant-addition-system = le système
assistant-addition-shell = le shell
assistant-addition-model = le modèle
assistant-addition-date = la date
assistant-addition-codex = ses propres consignes (plusieurs milliers de jetons)
assistant-image-not-accepted = Ce modèle n’accepte pas les images. Retirez-les ou choisissez un autre modèle (« Accepte les images » dans les réglages).
assistant-image-too-many = Trop d’images : 4 au plus par question et 16 par conversation.
assistant-image-too-large = Cette image est trop grande.
assistant-image-unreadable = Ce fichier est illisible : seules les images PNG sont prises en charge.
assistant-image-hint = Collez une image pour la joindre
assistant-images-not-masked = Les secrets dans les images ne sont pas masqués : vérifiez-les avant l’envoi.
assistant-remove-image = Retirer cette image
assistant-remove-images = Retirer les images
assistant-placeholder = Posez une question
assistant-send = Envoyer
assistant-waiting = En attente de la réponse…
assistant-cancelled = Demande annulée.
assistant-error-missing-key = Pas de clé d'API : enregistrez-en une dans le trousseau du système ou renseignez api_key_env.
assistant-error-missing-variable = La variable { $name } n'est pas définie.
assistant-error-keychain-unavailable = Aucun trousseau système n'est disponible.
assistant-error-keychain-locked = Le trousseau du système est verrouillé.
assistant-error-keychain = Le trousseau a échoué : { $detail }
assistant-error-network = Le serveur n'a pas répondu : { $detail }
assistant-error-redirected = Le serveur a redirigé la demande, ce qui n'est pas suivi.
assistant-error-no-model-list = Le serveur n’a pas répondu avec une liste de modèles.
assistant-error-status = Erreur HTTP { $code } : { $detail }
assistant-error-server = Le serveur a signalé une erreur : { $detail }
assistant-error-interrupted = La réponse a été interrompue.
assistant-error-refused = Le modèle a refusé de répondre.
assistant-error-truncated = La réponse a été coupée à sa taille maximale.
assistant-error-not-found = La commande { $name } est introuvable. Indiquez son chemin avec la clé command.
assistant-error-missing-header = Le trousseau n’a pas de valeur pour l’en-tête { $name }. Saisissez-la dans les réglages du fournisseur.
assistant-error-old-version = La version { $found } de la commande est trop ancienne : il faut la { $needed } ou une plus récente.
assistant-error-unrestricted = La commande n'était pas limitée à répondre et a été arrêtée.
assistant-error-unsupported = Cette commande n'est pas prise en charge sur ce système.
assistant-error-command = La commande a échoué : { $detail }
assistant-insert = Insérer
assistant-insert-hidden-character = Cette commande contient des caractères cachés, montrés sous la forme <U+…> : elle ne peut être que copiée.
assistant-insert-not-at-prompt = Le shell doit attendre à son invite, avec l’intégration shell.
assistant-insert-control-character = Cette commande contient des caractères de contrôle : copiez-la et vérifiez-la.
assistant-insert-several-lines = Plusieurs lignes : sans « bracketed paste », elles s’exécuteraient.
assistant-execute = Exécuter
assistant-execute-cannot-keep-line = Ce shell ne peut pas mettre la saisie de côté : ouvrez un nouveau pane, avec l’intégration shell et le collage entre crochets.

## Assistant section of the settings

choice-ai-type = { $kind ->
   *[claude-code] Claude Code
    [codex] Codex
    [openai] API au format OpenAI
    [anthropic] API Anthropic
}
choice-ai-auth = { $auth ->
   *[bearer] Authorization: Bearer
    [x-api-key] x-api-key
}
choice-ai-preview = { $preview ->
   *[auto] Avant un envoi à un fournisseur distant
    [always] Avant chaque envoi
}
settings-ai-first-provider = Le premier de la liste
settings-ai-last-used-provider = Le dernier utilisé
settings-ai-providers-hint = Les modèles que l’assistant peut interroger : une commande déjà installée, ou une API.
settings-ai-no-providers = Aucun fournisseur pour l’instant.
settings-ai-new-provider = Nouveau fournisseur
settings-ai-name = Nom
settings-ai-name-hint = Lettres, chiffres, - et _. Il ne peut plus être changé ensuite.
settings-ai-name-taken = Un fournisseur porte déjà ce nom.
settings-ai-type = Type
settings-ai-type-hint = Une commande utilise son propre compte ; une API demande une clé, sauf si elle est locale.
settings-ai-model = Modèle
settings-ai-model-hint = Obligatoire. Saisissez un nom, ou chargez la liste du serveur.
settings-ai-model-hint-claude = Vide pour le modèle par défaut de la commande, un alias comme sonnet ou opus, ou un nom complet comme claude-sonnet-5-6.
settings-ai-model-hint-codex = Vide pour le modèle par défaut de la commande, ou le nom complet d’un modèle.
settings-ai-models-load = Charger les modèles
settings-ai-models-loading = Chargement des modèles…
settings-ai-models-filter = Filtrer les modèles
settings-ai-models-empty = Le serveur ne liste aucun modèle.
settings-ai-models-no-match = Aucun modèle ne correspond.
settings-ai-address = Adresse
settings-ai-address-hint = Par défaut : l’adresse publique de l’API. http seulement vers cet ordinateur.
settings-ai-key-variable = Variable de la clé
settings-ai-key-variable-hint = Variable d’environnement qui contient la clé. Si elle est renseignée, le trousseau n’est pas lu.
settings-ai-auth = En-tête de la clé
settings-ai-auth-hint = Façon d'envoyer la clé. Chaque format a la sienne par défaut.
settings-ai-headers = En-têtes HTTP
settings-ai-headers-hint = Envoyés avec chaque demande. {"{session_id}"} désigne un identifiant de la conversation. La valeur d’un en-tête secret est gardée dans le trousseau du système, pas dans le fichier, et n’est jamais réaffichée.
settings-ai-header-name = Nom
settings-ai-header-value = Valeur
settings-ai-header-add = Ajouter un en-tête
settings-ai-header-remove = Retirer
settings-ai-header-secret = Secret
settings-ai-header-stored = Enregistrée dans le trousseau
settings-ai-offered = Modèles proposés
settings-ai-offered-hint = Listés dans le panneau, avec le modèle par défaut. Saisissez leurs noms, ou chargez la liste du serveur et cochez-les.
settings-ai-offered-add = Ajouter un modèle
settings-ai-offered-images = Accepte les images
settings-ai-key = Clé d’API
settings-ai-key-hint = Enregistrée dans le trousseau du système, jamais réaffichée.
settings-ai-key-placeholder = Saisir une clé à enregistrer
settings-ai-key-remove = Retirer la clé
settings-ai-key-stored = Enregistré dans le trousseau.
settings-ai-key-removed = Retiré du trousseau.
settings-ai-use-variable = Sans trousseau, placez la clé dans une variable d’environnement et indiquez son nom ci-dessus.
settings-ai-command = Commande
settings-ai-command-hint = Chemin de la commande. Par défaut : cherchée dans le PATH.
settings-ai-preview = Montrer le contenu
settings-ai-preview-hint = Une API locale le reçoit directement, sauf avec « avant chaque envoi ».
settings-ai-save = Enregistrer
settings-ai-delete = Supprimer
settings-ai-delete-confirm = Supprimer ce fournisseur et ce que le trousseau garde pour lui ?
settings-ai-cancel = Annuler
settings-ai-test = Tester
settings-ai-test-hint = Envoie une phrase fixe, rien de votre terminal.
settings-ai-testing = Test en cours…
settings-ai-test-ok = Le fournisseur a répondu.
